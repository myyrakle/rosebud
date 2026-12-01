//! 이름·호스트명으로 기기 종류를 짐작한다.

use std::sync::LazyLock;

use regex::Regex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Laptop,
    Desktop,
    Server,
    Container,
    Phone,
    Tablet,
    Tv,
    Ap,
    Printer,
    Network,
    Unknown,
}

pub const ALL: [Kind; 11] = [
    Kind::Laptop,
    Kind::Desktop,
    Kind::Server,
    Kind::Container,
    Kind::Phone,
    Kind::Tablet,
    Kind::Tv,
    Kind::Ap,
    Kind::Printer,
    Kind::Network,
    Kind::Unknown,
];

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Laptop => "laptop",
            Kind::Desktop => "desktop",
            Kind::Server => "server",
            Kind::Container => "container",
            Kind::Phone => "phone",
            Kind::Tablet => "tablet",
            Kind::Tv => "tv",
            Kind::Ap => "ap",
            Kind::Printer => "printer",
            Kind::Network => "network",
            Kind::Unknown => "unknown",
        }
    }
    pub fn from_key(k: &str) -> Kind {
        ALL.into_iter().find(|x| x.key() == k).unwrap_or(Kind::Unknown)
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Laptop => "노트북",
            Kind::Desktop => "데스크톱",
            Kind::Server => "서버·미니PC",
            Kind::Container => "가상 머신·컨테이너",
            Kind::Phone => "휴대폰",
            Kind::Tablet => "태블릿",
            Kind::Tv => "TV",
            Kind::Ap => "무선 AP·스위치",
            Kind::Printer => "프린터",
            Kind::Network => "네트워크 장비",
            Kind::Unknown => "알 수 없음",
        }
    }
    /// lucide 아이콘 이름.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Laptop => "laptop",
            Kind::Desktop => "monitor",
            Kind::Server => "server",
            Kind::Container => "box",
            Kind::Phone => "smartphone",
            Kind::Tablet => "tablet",
            Kind::Tv => "tv",
            Kind::Ap => "wifi",
            Kind::Printer => "printer",
            Kind::Network => "router",
            Kind::Unknown => "circle-question-mark",
        }
    }
}

static RULES: LazyLock<Vec<(Regex, Kind)>> = LazyLock::new(|| {
    [
        (r"colima|docker|container|\bvm\b|virtual|qemu|vmware|parallels", Kind::Container),
        (r"mac\s?mini|minipc|elitemini|venus|nuc|server|nas|synology|proxmox", Kind::Server),
        (r"wifi|\bap\b|access ?point|switch|davolink|iptime|unifi|tplink|tp-link", Kind::Ap),
        (r"router|mikrotik|gateway", Kind::Network),
        (r"iphone|galaxy|sm-|\bs2\d|android|pixel|phone|폰", Kind::Phone),
        (r"ipad|tab|태블릿", Kind::Tablet),
        (r"\btv\b|webos|bravia|chromecast|appletv|apple-tv", Kind::Tv),
        (r"printer|epson|canon|brother|laserjet|프린터", Kind::Printer),
        (r"macbook|imac|\bmac\b|laptop|notebook|노트북", Kind::Laptop),
        (r"desktop|windows|\bpc\b|msft|workstation", Kind::Desktop),
    ]
    .into_iter()
    .map(|(re, k)| (Regex::new(re).unwrap(), k))
    .collect()
});

pub fn guess(hints: &[&str]) -> Kind {
    let text = hints
        .iter()
        .filter(|h| !h.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    RULES
        .iter()
        .find(|(re, _)| re.is_match(&text))
        .map(|(_, k)| *k)
        .unwrap_or(Kind::Unknown)
}

/// VPN 피어: 서버로 보이면 서버, 사람 이름이면 아바타(None).
pub fn guess_peer(name: &str, hint: &str) -> Option<Kind> {
    static SERVER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bvm\b|azure|aws|gcp|cloud|server|서버|node|vps").unwrap());
    let text = format!("{name} {hint}").to_lowercase();
    if SERVER.is_match(&text) {
        return Some(Kind::Server);
    }
    match guess(&[name, hint]) {
        Kind::Unknown => None,
        k => Some(k),
    }
}

/// 아바타 글자: 한글 이름은 마지막 두 글자, 영문은 단어 첫 글자 둘.
pub fn initials(name: &str) -> String {
    let n = name.trim();
    if n.is_empty() {
        return "?".into();
    }
    if n.chars().any(|c| ('가'..='힣').contains(&c)) {
        let chars: Vec<char> = n.chars().filter(|c| !c.is_whitespace()).collect();
        return chars[chars.len().saturating_sub(2)..].iter().collect();
    }
    let parts: Vec<&str> = n
        .split(|c: char| c.is_whitespace() || "._-".contains(c))
        .filter(|p| !p.is_empty())
        .collect();
    let s: String = if parts.len() > 1 {
        parts[0].chars().take(1).chain(parts[1].chars().take(1)).collect()
    } else {
        n.chars().take(2).collect()
    };
    s.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses() {
        assert_eq!(guess(&["Jinho-MacBook-Pro"]), Kind::Laptop);
        assert_eq!(guess(&["", "Galaxy-S23"]), Kind::Phone);
        assert_eq!(guess(&["macmini-2"]), Kind::Server);
        assert_eq!(guess(&["xyz"]), Kind::Unknown);
        assert_eq!(guess_peer("node-3", ""), Some(Kind::Server));
        assert_eq!(guess_peer("민수", "wg"), None);
    }

    #[test]
    fn initials_work() {
        assert_eq!(initials("김민수"), "민수");
        assert_eq!(initials("john doe"), "JD");
        assert_eq!(initials("admin"), "AD");
    }
}
