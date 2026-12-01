//! 방화벽·NAT·mangle 규칙을 한국어 문장으로 푼다.

use super::{Row, RowExt, Tone};

const SKIP: &[&str] = &[
    ".id",
    "chain",
    "action",
    "comment",
    "disabled",
    "dynamic",
    "invalid",
    "bytes",
    "packets",
    "log",
    "log-prefix",
    "to-addresses",
    "to-ports",
    "place-before",
    "passthrough",
    "_table",
];

fn neg(v: &str) -> (bool, &str) {
    match v.strip_prefix('!') {
        Some(x) => (true, x),
        None => (false, v),
    }
}

fn phrase(k: &str, v: &str) -> Option<String> {
    let (n, x) = neg(v);
    Some(match k {
        "protocol" => v.to_uppercase(),
        "dst-port" => format!("포트 {v}"),
        "src-port" => format!("출발 포트 {v}"),
        "src-address" => {
            if n {
                format!("출발지 {x} 제외")
            } else {
                format!("{x}에서")
            }
        }
        "dst-address" => {
            if n {
                format!("목적지 {x} 제외")
            } else {
                format!("{x}(으)로")
            }
        }
        "src-address-list" => {
            if n {
                format!("[{x}] 목록 외 출발")
            } else {
                format!("[{x}] 목록에서")
            }
        }
        "dst-address-list" => {
            if n {
                format!("[{x}] 목록 외 목적지")
            } else {
                format!("[{x}] 목록으로")
            }
        }
        "in-interface" => {
            if n {
                format!("{x} 말고 다른 곳으로 들어옴")
            } else {
                format!("{x}로 들어옴")
            }
        }
        "out-interface" => {
            if n {
                format!("{x} 말고 다른 곳으로 나감")
            } else {
                format!("{x}로 나감")
            }
        }
        "in-interface-list" => {
            if n {
                format!("{x} 쪽이 아닌 곳에서 들어옴")
            } else {
                format!("{x} 쪽에서 들어옴")
            }
        }
        "out-interface-list" => {
            if n {
                format!("{x} 쪽이 아닌 곳으로 나감")
            } else {
                format!("{x} 쪽으로 나감")
            }
        }
        "connection-state" => v
            .split(',')
            .map(|s| match s.trim() {
                "new" => "새 연결",
                "established" => "이미 맺은 연결",
                "related" => "관련 연결",
                "untracked" => "추적 안 함",
                "invalid" => "잘못된 패킷",
                other => other,
            })
            .collect::<Vec<_>>()
            .join("·"),
        "connection-nat-state" => {
            if x == "dstnat" {
                (if n {
                    "포트포워딩 안 된 연결"
                } else {
                    "포트포워딩된 연결"
                })
                .to_string()
            } else {
                format!("{x}{}", if n { " 아님" } else { "" })
            }
        }
        "dst-address-type" => {
            if v == "local" {
                "라우터 자신에게 옴".into()
            } else {
                format!("목적지 유형 {v}")
            }
        }
        "ipsec-policy" => match v {
            "in,ipsec" => "IPsec 터널로 들어온 것".into(),
            "out,ipsec" => "IPsec 터널로 나갈 것".into(),
            "out,none" | "in,none" => "IPsec 터널이 아닌 것".into(),
            _ => format!("IPsec {v}"),
        },
        _ => return None,
    })
}

/// 동작 이름과 색.
pub fn action(a: &str) -> (String, Tone) {
    let (l, t) = match a {
        "accept" => ("허용", Tone::Ok),
        "drop" => ("차단", Tone::Bad),
        "reject" => ("거부", Tone::Bad),
        "masquerade" => ("공인 IP로 변환", Tone::Idle),
        "dst-nat" => ("전달", Tone::Idle),
        "src-nat" => ("출발지 변환", Tone::Idle),
        "fasttrack" | "fasttrack-connection" => ("빠른 경로", Tone::Idle),
        "mark-connection" => ("연결 표시", Tone::Idle),
        "mark-routing" => ("경로 표시", Tone::Idle),
        "add-src-to-address-list" => ("출발지 목록 추가", Tone::Idle),
        "log" => ("기록", Tone::Idle),
        "jump" => ("이동", Tone::Idle),
        "return" => ("복귀", Tone::Idle),
        "passthrough" => ("통과", Tone::Idle),
        other => return (other.to_string(), Tone::Idle),
    };
    (l.to_string(), t)
}

/// 동작별 아이콘.
pub fn action_icon(a: &str) -> &'static str {
    match a {
        "accept" => "circle-check",
        "drop" => "ban",
        "reject" => "circle-x",
        "fasttrack-connection" | "fasttrack" => "zap",
        "dst-nat" | "src-nat" | "netmap" => "arrow-right-left",
        "masquerade" => "shuffle",
        "redirect" | "jump" => "corner-down-right",
        "mark-connection" | "mark-routing" | "mark-packet" => "tag",
        "return" => "undo-2",
        "log" => "file-text",
        _ => "circle-dot",
    }
}

/// 조건 목록(문장 조각).
pub fn conditions(r: &Row) -> Vec<String> {
    let mut parts = Vec::new();
    for (k, v) in r {
        let v = v.as_str().unwrap_or("");
        if SKIP.contains(&k.as_str()) || v.is_empty() {
            continue;
        }
        match phrase(k, v) {
            Some(p) => parts.push(p),
            None if !(k.starts_with("new-") || k.starts_with("jump-target") || k.starts_with("address-list")) => {
                parts.push(format!("{k}={v}"))
            }
            None => {}
        }
    }
    parts
}

/// 동작 대상(전달 주소, 표시 이름 등).
pub fn target(r: &Row) -> String {
    if r.s("action") == "dst-nat" {
        let ports = r.s("to-ports");
        return format!(
            "{}{}",
            r.s("to-addresses"),
            if ports.is_empty() { String::new() } else { format!(":{ports}") }
        );
    }
    [r.s("new-routing-mark"), r.s("new-connection-mark"), r.s("jump-target")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sentences() {
        let r = json!({".id":"*1","chain":"input","action":"accept","protocol":"tcp","dst-port":"22","src-address":"!10.0.0.0/8","connection-state":"new,established","bytes":"5"});
        let r = r.as_object().unwrap();
        assert_eq!(
            conditions(r),
            vec!["TCP", "포트 22", "출발지 10.0.0.0/8 제외", "새 연결·이미 맺은 연결"]
        );
        let n = json!({"action":"dst-nat","to-addresses":"192.168.88.10","to-ports":"8080"});
        assert_eq!(target(n.as_object().unwrap()), "192.168.88.10:8080");
        assert_eq!(action("drop").1, Tone::Bad);
    }
}
