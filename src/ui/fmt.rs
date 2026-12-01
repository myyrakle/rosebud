//! 숫자·시간 표시.

/// RouterOS 기간 문자열("1w2d3h4m5s", "350ms")을 초로.
pub fn parse_duration(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let mut total = 0.0;
    let mut num = String::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_digit() {
            num.push(c);
            i += 1;
            continue;
        }
        let (unit, len) = if s[i..].starts_with("ms") {
            (0.001, 2)
        } else {
            (
                match c {
                    'w' => 604800.0,
                    'd' => 86400.0,
                    'h' => 3600.0,
                    'm' => 60.0,
                    's' => 1.0,
                    _ => 0.0,
                },
                1,
            )
        };
        if let Ok(n) = num.parse::<f64>() {
            total += n * unit;
        }
        num.clear();
        i += len;
    }
    Some(total)
}

pub fn human_duration(sec: Option<f64>) -> String {
    let Some(sec) = sec else { return "—".into() };
    let s = sec as u64;
    if sec < 60.0 {
        format!("{}초", sec.round() as u64)
    } else if sec < 3600.0 {
        format!("{}분", s / 60)
    } else if sec < 86400.0 {
        format!("{}시간 {}분", s / 3600, (s % 3600) / 60)
    } else {
        format!("{}일 {}시간", s / 86400, (s % 86400) / 3600)
    }
}

/// "3분 전". 값이 없으면 "—".
pub fn ago(s: &str) -> String {
    if s.is_empty() {
        "—".into()
    } else {
        format!("{} 전", human_duration(parse_duration(s)))
    }
}

/// 초당 비트를 (숫자, 단위)로.
pub fn bits(bps: f64) -> (String, &'static str) {
    if bps >= 1e9 {
        (format!("{:.2}", bps / 1e9), "Gbps")
    } else if bps >= 1e6 {
        (format!("{:.1}", bps / 1e6), "Mbps")
    } else if bps >= 1e3 {
        (format!("{:.0}", bps / 1e3), "Kbps")
    } else {
        (format!("{}", bps as u64), "bps")
    }
}

pub fn bits_str(bps: f64) -> String {
    let (v, u) = bits(bps);
    format!("{v} {u}")
}

pub fn bytes(b: f64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.1} {}", units[i])
    }
}

/// 1.2K / 3.4M 처럼 짧게.
pub fn compact(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.1}B", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1}K", n / 1e3)
    } else {
        format!("{}", n as u64)
    }
}

/// 천 단위 쉼표.
pub fn thousands(n: f64) -> String {
    let s = format!("{}", n as i64);
    let (sign, digits) = s.strip_prefix('-').map(|d| ("-", d)).unwrap_or(("", &s));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

pub fn pct(a: f64, b: f64) -> u32 {
    if b == 0.0 { 0 } else { (a / b * 100.0).round() as u32 }
}

pub fn ip_num(ip: &str) -> u64 {
    ip.split('.').fold(0, |n, p| n * 256 + p.parse::<u64>().unwrap_or(0))
}

/// "10.0.0.5/24" → "10.0.0.0/24".
pub fn net_of(cidr: &str) -> String {
    let (ip, len) = cidr.split_once('/').unwrap_or((cidr, "32"));
    let n = ip_num(ip) as u32;
    let l: u32 = len.parse().unwrap_or(32);
    let mask = if l == 0 { 0 } else { u32::MAX << (32 - l.min(32)) };
    let net = n & mask;
    format!("{}.{}.{}.{}/{len}", net >> 24, (net >> 16) & 255, (net >> 8) & 255, net & 255)
}

/// 파일 이름용 지금 시각 "YYYYMMDDHHMM"(UTC).
pub fn stamp() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}{:02}{:02}{:02}{:02}",
        now.year(),
        now.month() as u8,
        now.day(),
        now.hour(),
        now.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("1w2d3h4m5s"), Some(604800.0 + 2.0 * 86400.0 + 3.0 * 3600.0 + 245.0));
        assert!((parse_duration("350ms").unwrap() - 0.35).abs() < 1e-9);
        assert_eq!(parse_duration(""), None);
        assert_eq!(human_duration(Some(3700.0)), "1시간 1분");
        assert_eq!(ago("2m10s"), "2분 전");
    }

    #[test]
    fn numbers() {
        assert_eq!(bits_str(12_300_000.0), "12.3 Mbps");
        assert_eq!(bytes(1536.0), "1.5 KB");
        assert_eq!(thousands(1234567.0), "1,234,567");
        assert_eq!(net_of("10.0.0.5/24"), "10.0.0.0/24");
        assert_eq!(compact(1500.0), "1.5K");
    }
}
