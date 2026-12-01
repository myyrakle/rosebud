//! WireGuard 피어 도우미.

use super::{Row, RowExt};
use crate::ui::fmt::parse_duration;

/// 마지막 핸드셰이크가 3분 안이고 켜져 있으면 연결됨.
pub fn online(p: &Row) -> bool {
    parse_duration(p.s("last-handshake")).is_some_and(|s| s < 180.0) && !p.truthy("disabled")
}

/// 피어의 터널 IP(allowed-address 첫 항목).
pub fn wg_ip(p: &Row) -> &str {
    p.s("allowed-address")
        .split(',')
        .next()
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
}

pub fn name(p: &Row) -> &str {
    [p.s("name"), p.s("comment")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| wg_ip(p))
}
