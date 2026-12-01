//! 인터넷 회선(WAN) 상태. 장애 전환 기본 경로(comment "failover default <이름>")를 기준으로 회선을 찾는다.

use std::collections::HashMap;

use super::{Row, RowExt, Tone};

/// 회선 상태를 만드는 데 필요한 RouterOS 경로.
pub const SOURCES: [&str; 5] = [
    "ip/route?dst-address=0.0.0.0/0&routing-table=main",
    "interface",
    "ip/address",
    "ip/firewall/mangle",
    "ip/dhcp-client",
];

#[derive(Clone, Debug)]
pub struct Wan {
    pub name: String,
    pub route_id: String,
    pub distance: i64,
    pub disabled: bool,
    pub active: bool,
    pub tone: Tone,
    pub status: &'static str,
    /// 장애 감지용 목적지(recursive 경로의 gateway).
    pub probe: String,
    pub gateway: String,
    pub ip: String,
    /// 이 회선으로만 나가는 출발지(mangle egress-<이름>).
    pub vip: String,
}

pub fn build(routes: &[Row], ifaces: &[Row], addrs: &[Row], mangle: &[Row], dhcpc: &[Row]) -> Vec<Wan> {
    let if_by_name: HashMap<&str, &Row> = ifaces.iter().map(|i| (i.s("name"), i)).collect();
    let mut vip: HashMap<String, String> = HashMap::new();
    for m in mangle {
        if let Some(t) = m.s("new-connection-mark").strip_prefix("egress-")
            && m.s("action") == "mark-connection"
            && !m.s("src-address").is_empty()
        {
            vip.insert(t.to_string(), m.s("src-address").to_string());
        }
    }
    let empty = Row::new();
    let mut wans: Vec<Wan> = routes
        .iter()
        .filter_map(|r| {
            let name = r
                .s("comment")
                .strip_prefix("failover default ")?
                .split_whitespace()
                .next()?
                .to_string();
            let iface = if_by_name.get(name.as_str()).copied().unwrap_or(&empty);
            let addr = addrs.iter().find(|a| a.s("interface") == name);
            let dc = dhcpc.iter().find(|d| d.s("interface") == name);
            let disabled = r.truthy("disabled");
            let active = r.truthy("active");
            let unreachable = r.truthy("inactive") && !disabled;
            let down = !iface.truthy("running") || iface.truthy("disabled");
            let (tone, status) = if disabled {
                (Tone::Idle, "꺼짐")
            } else if down {
                (Tone::Bad, "링크 끊김")
            } else if unreachable {
                (Tone::Bad, "응답 없음")
            } else if active {
                (Tone::Ok, "사용 중")
            } else {
                (Tone::Ok, "대기")
            };
            let gw = r.s("immediate-gw").split('%').next().unwrap_or("");
            let gateway = if gw.is_empty() {
                dc.map(|d| d.s("gateway")).unwrap_or("")
            } else {
                gw
            };
            let ip = addr
                .map(|a| a.s("address"))
                .filter(|s| !s.is_empty())
                .or(dc.map(|d| d.s("address")))
                .unwrap_or("");
            Some(Wan {
                route_id: r.id().to_string(),
                distance: r.s("distance").parse().unwrap_or(0),
                disabled,
                active,
                tone,
                status,
                probe: r.s("gateway").to_string(),
                gateway: gateway.to_string(),
                ip: ip.split('/').next().unwrap_or("").to_string(),
                vip: vip.get(&name).cloned().unwrap_or_default(),
                name,
            })
        })
        .collect();
    wans.sort_by_key(|w| w.distance);
    wans
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(v: serde_json::Value) -> Row {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn builds_failover_lines() {
        let routes = [
            row(
                json!({".id":"*2","comment":"failover default wan2 (prio 2)","distance":"2","gateway":"192.0.2.53","inactive":"false","active":"false","disabled":"false"}),
            ),
            row(
                json!({".id":"*1","comment":"failover default ether1 (prio 1)","distance":"1","gateway":"198.51.100.1","active":"true","immediate-gw":"203.0.113.254%ether1","disabled":"false"}),
            ),
            row(json!({".id":"*9","comment":"main","distance":"1"})),
        ];
        let ifaces = [
            row(json!({"name":"ether1","running":"true"})),
            row(json!({"name":"wan2","running":"false"})),
        ];
        let addrs = [row(json!({"interface":"ether1","address":"203.0.113.10/24"}))];
        let mangle = [row(
            json!({"action":"mark-connection","new-connection-mark":"egress-wan2","src-address":"192.168.88.220"}),
        )];
        let w = build(&routes, &ifaces, &addrs, &mangle, &[]);
        assert_eq!(w.len(), 2);
        assert_eq!(
            (w[0].name.as_str(), w[0].status, w[0].ip.as_str(), w[0].gateway.as_str()),
            ("ether1", "사용 중", "203.0.113.10", "203.0.113.254")
        );
        assert_eq!(
            (w[1].name.as_str(), w[1].status, w[1].vip.as_str()),
            ("wan2", "링크 끊김", "192.168.88.220")
        );
    }
}
