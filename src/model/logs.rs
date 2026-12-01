//! RouterOS 로그를 한국어로 풀고, 같은 메시지가 이어지면 묶는다.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::{Row, RowExt, Tone};

fn via(v: &str) -> String {
    match v {
        "web" => "웹",
        "ssh" => "SSH",
        "api" => "API",
        "rest-api" => "REST API",
        "winbox" => "WinBox",
        "telnet" => "Telnet",
        "ftp" => "FTP",
        _ => v,
    }
    .to_string()
}

/// 받침에 맞는 조사 "로/으로".
fn ro(word: &str) -> String {
    let Some(c) = word.chars().last() else { return String::new() };
    let code = c as u32;
    if !(0xAC00..=0xD7A3).contains(&code) {
        return format!("{word}로");
    }
    let jong = (code - 0xAC00) % 28;
    if jong == 0 || jong == 8 {
        format!("{word}로")
    } else {
        format!("{word}으로")
    }
}

fn obj(w: &str) -> String {
    match w.to_lowercase().as_str() {
        "address list entry" => "주소 목록 항목",
        "dhcp lease" => "DHCP 임대",
        "filter rule" => "방화벽 규칙",
        "nat rule" => "NAT 규칙",
        "mangle rule" => "표시 규칙",
        "route" => "경로",
        "ip address" => "IP 주소",
        "interface" => "인터페이스",
        "wireguard peer" => "VPN 피어",
        "user" => "사용자",
        "service" => "관리 서비스",
        "dns" => "DNS",
        "item" => "항목",
        "static dns entry" => "내부 도메인",
        _ => return w.to_string(),
    }
    .to_string()
}

type Rule = (Regex, fn(&Captures) -> String);

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let r = |s: &str| Regex::new(s).unwrap();
    let g = |c: &Captures, i: usize| c.get(i).map(|m| m.as_str().to_string()).unwrap_or_default();
    let _ = g;
    vec![
        (r(r"^login failure for user (\S+) from (\S+) via (\S+)"), |c| {
            format!("로그인 실패 — {}, {}에서 {} 시도", &c[1], &c[2], ro(&via(&c[3])))
        }),
        (r(r"^user (\S+) logged in from (\S+) via (\S+)"), |c| {
            format!("{} 로그인 — {}, {}", &c[1], &c[2], via(&c[3]))
        }),
        (r(r"^user (\S+) logged in via (\S+)"), |c| {
            format!("{} 로그인 — {}", &c[1], via(&c[2]))
        }),
        (r(r"^user (\S+) logged out from (\S+) via (\S+)"), |c| {
            format!("{} 로그아웃 — {}, {}", &c[1], &c[2], via(&c[3]))
        }),
        (r(r"^user (\S+) logged out via (\S+)"), |c| {
            format!("{} 로그아웃 — {}", &c[1], via(&c[2]))
        }),
        (r(r"^(\S+) assigned (\S+) for (\S+)\s*(.*)$"), |c| {
            let host = if c[4].is_empty() { &c[3] } else { &c[4] };
            format!("IP 배정 — {host}에 {}", &c[2])
        }),
        (r(r"^(\S+) deassigned (\S+) for (\S+)\s*(.*)$"), |c| {
            let host = if c[4].is_empty() { &c[3] } else { &c[4] };
            format!("IP 반납 — {host}가 {} 반납", &c[2])
        }),
        (r(r"^possible SYN flooding on tcp port (\d+)"), |c| {
            format!("SYN 폭주 공격 의심 — TCP {}번 포트", &c[1])
        }),
        (r(r"^cache full, not storing"), |_| {
            "DNS 캐시가 가득 차 새 결과를 저장하지 못함".into()
        }),
        (r(r"^(\S+) link up"), |c| format!("{} 연결됨", &c[1])),
        (r(r"^(\S+) link down"), |c| format!("{} 끊김", &c[1])),
        (r(r"^executing script from (\S+) failed"), |c| {
            format!("{}에서 보낸 스크립트 실행 실패", &c[1])
        }),
        (r(r"bad command name (\S+)"), |c| format!("알 수 없는 명령 \"{}\"", &c[1])),
        (r(r"^(.+) (added|changed|removed) by (\S+?)(?::|$)"), |c| {
            let act = match &c[2] {
                "added" => "추가",
                "changed" => "변경",
                _ => "삭제",
            };
            let by = &c[3];
            let who = if by.contains("api") {
                "API로".to_string()
            } else {
                let b = by.split('@').next().unwrap_or(by);
                let b = b.rsplit('/').next().unwrap_or(b);
                format!("{}에서", via(b))
            };
            format!("{} {act} — {who}", obj(&c[1]))
        }),
        (r(r"^router rebooted"), |_| "라우터 재부팅됨".into()),
        (r(r"^cloud change time (.+) => (.+)$"), |c| {
            format!("인터넷 시간으로 시계 맞춤 — {} → {}", &c[1], &c[2])
        }),
    ]
});

pub fn translate(msg: &str) -> Option<String> {
    RULES.iter().find_map(|(re, f)| re.captures(msg).map(|c| f(&c)))
}

pub fn level(topics: &str) -> Tone {
    if topics.contains("critical") || topics.contains("error") {
        Tone::Bad
    } else if topics.contains("warning") {
        Tone::Warn
    } else {
        Tone::Idle
    }
}

/// 필터 칩 분류: (키, 이름, 아이콘).
pub const CATEGORIES: [(&str, &str, &str); 8] = [
    ("login", "로그인", "key-round"),
    ("dhcp", "IP 배정", "network"),
    ("vpn", "VPN", "waypoints"),
    ("iface", "포트·회선", "cable"),
    ("config", "설정 변경", "settings-2"),
    ("script", "스크립트", "file-code-2"),
    ("dns", "DNS", "globe"),
    ("firewall", "방화벽", "shield"),
];

pub fn in_category(key: &str, topics: &str) -> bool {
    let t: Vec<&str> = topics.split(',').collect();
    let has = |x: &str| t.contains(&x);
    match key {
        "login" => has("account"),
        "dhcp" => has("dhcp"),
        "vpn" => has("wireguard"),
        "iface" => has("interface") || has("bridge"),
        "config" => has("system") && !has("account"),
        "script" => has("script"),
        "dns" => has("dns"),
        "firewall" => has("firewall"),
        _ => false,
    }
}

pub fn category_of(topics: &str) -> Option<(&'static str, &'static str, &'static str)> {
    CATEGORIES.into_iter().find(|(k, _, _)| in_category(k, topics))
}

fn cat_label(t: &str) -> Option<&'static str> {
    Some(match t {
        "account" => "로그인",
        "dhcp" => "IP 배정",
        "wireguard" => "VPN",
        "interface" => "포트",
        "bridge" => "브리지",
        "system" => "시스템",
        "script" => "스크립트",
        "dns" => "DNS",
        "firewall" => "방화벽",
        "critical" => "심각",
        "error" => "오류",
        "warning" => "경고",
        _ => return None,
    })
}

/// 로그 줄 하나를 그릴 때 필요한 값.
pub struct Line {
    pub id: String,
    pub tone: Tone,
    /// 분류 아이콘(없으면 점).
    pub icon: Option<&'static str>,
    pub category: String,
    pub date: String,
    pub time: String,
    pub text: String,
    /// 번역했을 때 원문.
    pub original: Option<String>,
    pub count: usize,
    /// 묶인 것 중 가장 이른 시각(HH:MM).
    pub first: Option<String>,
}

impl Line {
    pub fn from_row(l: &Row) -> Self {
        let topics = l.s("topics");
        let ts: Vec<&str> = topics.split(',').collect();
        let cat = ts
            .iter()
            .find(|t| cat_label(t).is_some() && !["critical", "error", "warning", "system"].contains(t))
            .copied()
            .or_else(|| ts.contains(&"system").then_some("system"))
            .unwrap_or("");
        let category = category_of(topics);
        let time = l.s("time");
        let (date, time) = time
            .split_once(' ')
            .map(|(d, t)| (d.to_string(), t.to_string()))
            .unwrap_or((String::new(), time.to_string()));
        let msg = l.s("message");
        let translated = translate(msg);
        Line {
            id: l.id().to_string(),
            tone: level(topics),
            icon: category.map(|c| c.2),
            category: category.map(|c| c.1).or_else(|| cat_label(cat)).unwrap_or("").to_string(),
            date,
            time,
            original: translated.as_ref().map(|_| msg.to_string()),
            text: translated.unwrap_or_else(|| msg.to_string()),
            count: 1,
            first: None,
        }
    }

    /// 짧은 시각: 일반 HH:MM:SS, compact 는 "MM-DD HH:MM".
    pub fn short_time(&self, compact: bool) -> String {
        if compact {
            let d = self.date.get(5..).map(|d| format!("{d} ")).unwrap_or_default();
            format!("{d}{}", self.time.get(..5).unwrap_or(&self.time))
        } else {
            self.time.get(..8).unwrap_or(&self.time).to_string()
        }
    }
}

fn key(l: &Row) -> String {
    static REPEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\[ignoring repeated messages\]").unwrap());
    let msg = l.s("message");
    let text = translate(msg).unwrap_or_else(|| msg.to_string());
    format!("{}|{}", l.s("topics"), REPEAT.replace(&text, ""))
}

/// 이어지는 같은 메시지를 한 줄로 묶는다. 입력은 최신순이어야 한다.
pub fn group(rows: &[Row]) -> Vec<Line> {
    let mut out: Vec<(String, Line)> = Vec::new();
    for l in rows {
        let k = key(l);
        if let Some((last_key, last)) = out.last_mut()
            && *last_key == k
        {
            last.count += 1;
            last.first = l.s("time").rsplit(' ').next().map(|t| t.get(..5).unwrap_or(t).to_string());
            continue;
        }
        out.push((k, Line::from_row(l)));
    }
    out.into_iter().map(|(_, l)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn translates() {
        assert_eq!(
            translate("login failure for user admin from 192.0.2.9 via winbox").unwrap(),
            "로그인 실패 — admin, 192.0.2.9에서 WinBox로 시도"
        );
        assert_eq!(translate("ether1 link down").unwrap(), "ether1 끊김");
        assert_eq!(translate("filter rule changed by admin").unwrap(), "방화벽 규칙 변경 — admin에서");
        assert!(translate("something else").is_none());
    }

    #[test]
    fn groups_repeats() {
        let r = |t: &str| {
            json!({ ".id": t, "time": format!("2026-01-01 10:0{t}:00"), "topics": "interface,info", "message": "ether2 link up" })
                .as_object()
                .unwrap()
                .clone()
        };
        let g = group(&[r("3"), r("2"), r("1")]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].count, 3);
        assert_eq!(g[0].first.as_deref(), Some("10:01"));
    }
}
