//! 개요: 인터넷 상태, 회선 연결도, 장비 상태, 트래픽, VPN, 최근 경고.
//! 영역마다 갱신 주기가 달라 조각(status 5초, traffic 2초, side 15초)으로 나눠 다시 받는다.

use std::{collections::BTreeMap, sync::Arc};

use askama::Template;
use axum::{
    Router,
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use serde_json::json;

use crate::{
    AppState,
    model::{Row, RowExt, logs, peer, wan},
    session::Sample,
    ui::{self, Ctx, Page, Raw, Shell, UiError, chart, fmt, render},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(page))
        .route("/overview/status", get(status_frag))
        .route("/overview/traffic", get(traffic_frag))
        .route("/overview/side", get(side_frag))
}

/// 회선 연결도의 회선 하나.
struct Line {
    name: String,
    tone: &'static str,
    active: bool,
    disabled: bool,
    y: f64,
    rate: String,
}

struct Stat {
    icon: &'static str,
    label: &'static str,
    value: String,
    href: &'static str,
    tone: &'static str,
}

#[derive(Template)]
#[template(path = "pages/overview_status.html")]
struct Status {
    online: bool,
    version: String,
    uptime: String,
    current: String,
    healthy: usize,
    total: usize,
    board: String,
    lines: Vec<Line>,
    stats: Vec<Stat>,
}

#[derive(Template)]
#[template(path = "pages/overview_traffic.html")]
struct Traffic {
    down: (String, &'static str),
    up: (String, &'static str),
    chart: Raw,
    iface: String,
}

struct PeerChip {
    name: String,
    hint: String,
    online: bool,
    seen: String,
}

#[derive(Template)]
#[template(path = "pages/overview_side.html")]
struct Side {
    groups: Vec<(String, usize, Vec<PeerChip>)>,
    alerts: Vec<logs::Line>,
}

#[derive(Template)]
#[template(path = "pages/overview.html")]
struct View {
    shell: Shell,
    status: Raw,
    traffic: Raw,
    side: Raw,
}

fn level(v: f64, warn: f64, bad: f64) -> &'static str {
    if v >= bad {
        "text-bad"
    } else if v >= warn {
        "text-warn"
    } else {
        ""
    }
}

async fn wans(ctx: &Ctx) -> Result<Vec<wan::Wan>, UiError> {
    let [a, b, c, d, e] = wan::SOURCES;
    let (routes, ifaces, addrs, mangle, dhcpc) = tokio::try_join!(ctx.list(a), ctx.list(b), ctx.list(c), ctx.list(d), ctx.list(e))?;
    Ok(wan::build(&routes, &ifaces, &addrs, &mangle, &dhcpc))
}

/// monitor-traffic 한 번(once). 인터페이스 이름 → 결과.
async fn rates(ctx: &Ctx, ifaces: &[String]) -> BTreeMap<String, Row> {
    if ifaces.is_empty() {
        return BTreeMap::new();
    }
    let r = ctx
        .cmd("interface/monitor-traffic", json!({ "interface": ifaces.join(","), "once": "" }))
        .await;
    crate::model::rows(r.unwrap_or_default())
        .into_iter()
        .map(|m| (m.s("name").to_string(), m))
        .collect()
}

async fn status(ctx: &Ctx) -> Result<String, UiError> {
    let (res, health, wans, arp, peers) = tokio::try_join!(
        ctx.one("system/resource"),
        ctx.list("system/health"),
        wans(ctx),
        ctx.list("ip/arp"),
        ctx.list("interface/wireguard/peers")
    )?;
    let names: Vec<String> = wans.iter().map(|w| w.name.clone()).collect();
    let rates = rates(ctx, &names).await;
    let n = wans.len().max(1);
    const H: f64 = 320.0;
    let lines = wans
        .iter()
        .enumerate()
        .map(|(i, w)| Line {
            name: w.name.clone(),
            tone: w.tone.class(),
            active: w.active,
            disabled: w.disabled,
            y: if n == 1 {
                H / 2.0
            } else {
                20.0 + i as f64 * (H - 40.0) / (n - 1) as f64
            },
            rate: rates
                .get(&w.name)
                .map(|r| {
                    let (v, u) = fmt::bits(r.num("rx-bits-per-second"));
                    format!("{v}{u}")
                })
                .unwrap_or_default(),
        })
        .collect();
    let used = |total: &str, free: &str| fmt::pct(res.num(total) - res.num(free), res.num(total)) as f64;
    let cpu = res.num("cpu-load");
    let mem = used("total-memory", "free-memory");
    let disk = used("total-hdd-space", "free-hdd-space");
    let temp = health.iter().find(|h| h.s("name") == "cpu-temperature").map(|h| h.num("value"));
    let online = arp.iter().filter(|a| a.truthy("complete") && a.s("interface") == "bridge").count();
    let peers_on = peers.iter().filter(|p| peer::online(p)).count();
    let current = wans.iter().find(|w| w.active);
    let stats = vec![
        Stat {
            icon: "cpu",
            label: "CPU",
            value: format!("{cpu}%"),
            href: "",
            tone: level(cpu, 70.0, 90.0),
        },
        Stat {
            icon: "memory-stick",
            label: "메모리",
            value: format!("{mem}%"),
            href: "",
            tone: level(mem, 70.0, 90.0),
        },
        Stat {
            icon: "thermometer",
            label: "온도",
            value: temp.map(|t| format!("{t}°C")).unwrap_or_else(|| "—".into()),
            href: "",
            tone: temp.map(|t| level(t, 65.0, 80.0)).unwrap_or(""),
        },
        Stat {
            icon: "hard-drive",
            label: "저장공간",
            value: format!("{disk}%"),
            href: "",
            tone: level(disk, 80.0, 95.0),
        },
        Stat {
            icon: "monitor",
            label: "접속 기기",
            value: format!("{online}대"),
            href: "/devices?f=online",
            tone: "",
        },
        Stat {
            icon: "waypoints",
            label: "VPN",
            value: format!("{peers_on}/{}", peers.len()),
            href: "/vpn",
            tone: "",
        },
    ];
    Status {
        online: current.is_some(),
        version: res.s("version").to_string(),
        uptime: fmt::human_duration(fmt::parse_duration(res.s("uptime"))),
        current: current.map(|w| w.name.clone()).unwrap_or_else(|| "—".into()),
        healthy: wans.iter().filter(|w| w.tone == crate::model::Tone::Ok).count(),
        total: wans.len(),
        board: [res.s("board-name"), "라우터"]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_string(),
        lines,
        stats,
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

/// 트래픽 그래프 기준 인터페이스: 지금 쓰는 회선(활성 기본 경로의 출구). 못 찾으면 ether1.
const FALLBACK_IFACE: &str = "ether1";

/// 그래프에 보여 주는 기간(초).
const WINDOW: i64 = 180;

async fn active_iface(ctx: &Ctx) -> String {
    let routes = ctx
        .list("ip/route?dst-address=0.0.0.0/0&routing-table=main&active=true")
        .await
        .unwrap_or_default();
    routes
        .iter()
        .find_map(|r| r.s("immediate-gw").split_once('%').map(|(_, i)| i.to_string()))
        .filter(|i| !i.is_empty())
        .unwrap_or_else(|| FALLBACK_IFACE.to_string())
}

async fn traffic(ctx: &Ctx) -> Result<String, UiError> {
    let iface = active_iface(ctx).await;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let measured = ctx
        .cmd("interface/monitor-traffic", json!({ "interface": iface, "once": "" }))
        .await
        .ok()
        .and_then(|v| crate::model::rows(v).into_iter().find(|m| m.s("name") == iface));
    // 측정에 실패하면 이력은 그대로 보여 주되 지금 값은 "—" 로 둔다(지난 값을 현재처럼 보이지 않게).
    let mut samples = match &measured {
        Some(r) => ctx.state.sessions.push_sample(
            &ctx.sid,
            "traffic",
            Sample {
                t: now,
                a: r.num("rx-bits-per-second"),
                b: r.num("tx-bits-per-second"),
            },
            2,
        ),
        None => ctx.state.sessions.samples(&ctx.sid, "traffic"),
    };
    samples.retain(|s| now - s.t <= WINDOW);
    let current = measured.map(|r| (fmt::bits(r.num("rx-bits-per-second")), fmt::bits(r.num("tx-bits-per-second"))));
    let labels: Vec<String> = samples.iter().map(|s| clock(s.t)).collect();
    let series = [
        chart::Series {
            label: "다운로드",
            color: "var(--chart-1)",
            values: samples.iter().map(|s| s.a).collect(),
            fill: true,
        },
        chart::Series {
            label: "업로드",
            color: "var(--chart-2)",
            values: samples.iter().map(|s| s.b).collect(),
            fill: true,
        },
    ];
    let mbps = |v: f64| format!("{}M", (v / 1e6).round());
    let dash = || ("—".to_string(), "");
    Traffic {
        down: current.as_ref().map(|c| c.0.clone()).unwrap_or_else(dash),
        up: current.as_ref().map(|c| c.1.clone()).unwrap_or_else(dash),
        chart: chart::timeseries(
            "ov-traffic",
            200,
            &labels,
            &series,
            &|v| if v >= 1e6 { mbps(v) } else { fmt::bits_str(v) },
            None,
        ),
        iface,
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

/// 유닉스 초 → "HH:MM:SS"(UTC 기준이 아니라 표본끼리 비교용 상대 시각이면 충분하지만, 보기 좋게 시각으로).
fn clock(t: i64) -> String {
    let d = time::OffsetDateTime::from_unix_timestamp(t).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!("{:02}:{:02}:{:02} UTC", d.hour(), d.minute(), d.second())
}

async fn side(ctx: &Ctx) -> Result<String, UiError> {
    let (peers, log) = tokio::try_join!(ctx.list("interface/wireguard/peers"), ctx.list("log"))?;
    let mut groups: Vec<(String, usize, Vec<PeerChip>)> = Vec::new();
    for p in &peers {
        let itf = p.s("interface").to_string();
        let chip = PeerChip {
            name: peer::name(p).to_string(),
            hint: format!("{} {itf}", p.s("comment")),
            online: peer::online(p),
            seen: if p.s("last-handshake").is_empty() {
                "미접속".into()
            } else {
                fmt::ago(p.s("last-handshake"))
            },
        };
        match groups.iter_mut().find(|g| g.0 == itf) {
            Some(g) => {
                g.1 += chip.online as usize;
                g.2.push(chip);
            }
            None => groups.push((itf, chip.online as usize, vec![chip])),
        }
    }
    let mut warn: Vec<Row> = log
        .into_iter()
        .filter(|l| ["error", "warning", "critical"].iter().any(|t| l.s("topics").contains(t)))
        .collect();
    warn.reverse();
    let mut alerts = logs::group(&warn);
    alerts.truncate(5);
    Side { groups, alerts }.render().map_err(|e| UiError(e.to_string()))
}

async fn page(ctx: Ctx) -> Page {
    let (shell, status, traffic, side) = tokio::join!(ctx.shell("/"), status(&ctx), traffic(&ctx), side(&ctx));
    Ok(render(View {
        shell,
        status: Raw(status?),
        traffic: Raw(traffic?),
        side: Raw(side?),
    }))
}

fn frag(r: Result<String, UiError>) -> Response {
    match r {
        Ok(html) => ([(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn status_frag(ctx: Ctx, headers: HeaderMap) -> Response {
    if !ui::is_htmx(&headers) {
        return Redirect::to("/").into_response();
    }
    frag(status(&ctx).await)
}

async fn traffic_frag(ctx: Ctx, headers: HeaderMap) -> Response {
    if !ui::is_htmx(&headers) {
        return Redirect::to("/").into_response();
    }
    frag(traffic(&ctx).await)
}

async fn side_frag(ctx: Ctx, headers: HeaderMap) -> Response {
    if !ui::is_htmx(&headers) {
        return Redirect::to("/").into_response();
    }
    frag(side(&ctx).await)
}
