//! VPN: WireGuard 인터페이스별 피어 목록, 피어별 데이터, 피어 추가(키 생성 + 클라이언트 설정 파일)·수정·삭제·켜고 끄기.
//! 피어 목록은 10초마다 조각(`/vpn/live`)으로 다시 받는다.
//! 새 피어의 개인키는 서버에서 만들어 설정 창에 한 번만 보여 준다. 디스크·변경 기록·로그에는 남기지 않고,
//! "파일로 저장" 링크를 위해 그 세션 메모리에만 10분 동안 둔다.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use askama::Template;
use axum::{
    Form, Router,
    body::Body,
    extract::{Path, Query},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Map, Value, json};

use crate::{
    AppState,
    model::{Row, RowExt, peer},
    ui::{
        self, Ctx, Page, Raw, Shell, UiError,
        chart::{self, BarItem},
        fmt,
        form::{Field, FormDialog, flag, val},
        render,
    },
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/vpn", get(page))
        .route("/vpn/live", get(live_frag))
        .route("/vpn/dialog/add", get(add_dialog))
        .route("/vpn/add", post(add))
        .route("/vpn/dialog/edit/{id}", get(edit_dialog))
        .route("/vpn/edit/{id}", post(edit))
        .route("/vpn/delete/{id}", post(remove))
        .route("/vpn/toggle/{id}", post(toggle))
        .route("/vpn/conf/{token}", get(download))
}

const SERIES: [(&str, &str); 2] = [("받음", "var(--chart-1)"), ("보냄", "var(--chart-2)")];

/// 표 한 줄.
struct PeerRow {
    id: String,
    name: String,
    hint: String,
    /// 이름이 있을 때만 이름 아래에 보이는 메모.
    comment: String,
    allowed: String,
    seen: String,
    endpoint: String,
    traffic: String,
    online: bool,
    disabled: bool,
}

impl PeerRow {
    fn from(p: &Row) -> Self {
        let name = peer::name(p).to_string();
        PeerRow {
            id: p.id().to_string(),
            hint: hint(p),
            comment: if p.s("name").is_empty() {
                String::new()
            } else {
                p.s("comment").to_string()
            },
            allowed: p.s("allowed-address").to_string(),
            seen: if p.s("last-handshake").is_empty() {
                String::new()
            } else {
                fmt::ago(p.s("last-handshake"))
            },
            endpoint: p.s("current-endpoint-address").to_string(),
            traffic: format!("{} / {}", fmt::bytes(p.num("rx")), fmt::bytes(p.num("tx"))),
            online: peer::online(p),
            disabled: p.truthy("disabled"),
            name,
        }
    }
    fn toggle_url(&self) -> String {
        format!("/vpn/toggle/{}", self.id)
    }
    fn delete_title(&self) -> String {
        format!("{} 삭제", self.name)
    }
}

/// WireGuard 인터페이스 하나(구역).
struct Iface {
    name: String,
    running: bool,
    net: String,
    port: String,
    online: usize,
    peers: Vec<PeerRow>,
}

impl Iface {
    fn add_url(&self) -> String {
        format!("/vpn/dialog/add?itf={}", ui::urlenc(&self.name))
    }
}

#[derive(Template)]
#[template(path = "pages/vpn_live.html")]
struct Live {
    on: usize,
    total: usize,
    bars: Raw,
    ifaces: Vec<Iface>,
}

impl Live {
    fn summary(&self) -> String {
        format!("{} / {} 연결", self.on, self.total)
    }
}

#[derive(Template)]
#[template(path = "pages/vpn.html")]
struct View {
    shell: Shell,
    live: Raw,
}

#[derive(Template)]
#[template(path = "pages/vpn_conf.html")]
struct Conf {
    name: String,
    text: String,
    token: String,
}

fn hint(p: &Row) -> String {
    format!("{} {}", p.s("comment"), p.s("interface"))
}

/// 인터페이스에 붙은 주소(CIDR). 없으면 "".
fn net_for<'a>(addrs: &'a [Row], itf: &str) -> &'a str {
    addrs.iter().find(|a| a.s("interface") == itf).map(|a| a.s("address")).unwrap_or("")
}

/// 인터페이스 대역에서 .100 부터 비어 있는 첫 주소(/32).
fn next_ip(net: &str, peers: &[Row], itf: &str) -> String {
    let parts: Vec<&str> = net.split('/').next().unwrap_or("").split('.').collect();
    if parts.len() < 3 {
        return String::new();
    }
    let used: Vec<&str> = peers.iter().filter(|p| p.s("interface") == itf).map(peer::wg_ip).collect();
    (100..255)
        .map(|i| format!("{}.{}.{}.{i}", parts[0], parts[1], parts[2]))
        .find(|ip| !used.contains(&ip.as_str()))
        .map(|ip| format!("{ip}/32"))
        .unwrap_or_default()
}

/// 클라이언트 설정 파일 내용(원본과 같은 형식).
fn client_conf(private: &str, allowed: &str, net: &str, server_pub: &str, endpoint: &str, port: &str, routes: &str) -> String {
    let prefix = net.split('/').nth(1).filter(|s| !s.is_empty()).unwrap_or("32");
    let net_cidr = if net.is_empty() { String::new() } else { fmt::net_of(net) };
    let allowed_ips: Vec<&str> = [routes, net_cidr.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    [
        "[Interface]".to_string(),
        format!(
            "PrivateKey = {}",
            if private.is_empty() {
                "<클라이언트 개인키>"
            } else {
                private
            }
        ),
        format!("Address = {}/{prefix}", allowed.split('/').next().unwrap_or("")),
        String::new(),
        "[Peer]".into(),
        format!("PublicKey = {server_pub}"),
        format!("Endpoint = {endpoint}:{port}"),
        format!("AllowedIPs = {}", allowed_ips.join(", ")),
        "PersistentKeepalive = 25".into(),
        String::new(),
    ]
    .join("\n")
}

/// 내려받을 파일 이름(글자·숫자·한글·.-_ 만).
fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' || ('가'..='힣').contains(&c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{safe}.conf")
}

// ---------- 설정 파일 임시 보관(내려받기용, 메모리에만) ----------

const CONF_TTL: Duration = Duration::from_secs(10 * 60);

struct Held {
    sid: String,
    name: String,
    text: String,
    at: Instant,
}

static HELD: LazyLock<Mutex<HashMap<String, Held>>> = LazyLock::new(Mutex::default);

fn hold(sid: &str, name: &str, text: &str) -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let mut raw = [0u8; 18];
    getrandom::fill(&mut raw).expect("난수를 만들 수 없음");
    let token = URL_SAFE_NO_PAD.encode(raw);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.retain(|_, h| h.at.elapsed() < CONF_TTL);
    held.insert(
        token.clone(),
        Held {
            sid: sid.into(),
            name: name.into(),
            text: text.into(),
            at: Instant::now(),
        },
    );
    token
}

// ---------- 화면 ----------

async fn live(ctx: &Ctx) -> Result<String, UiError> {
    let (ifaces, peers, addrs) = tokio::try_join!(
        ctx.list("interface/wireguard"),
        ctx.list("interface/wireguard/peers"),
        ctx.list("ip/address")
    )?;
    let mut active: Vec<&Row> = peers.iter().filter(|p| p.num("rx") + p.num("tx") > 0.0).collect();
    active.sort_by(|a, b| (b.num("rx") + b.num("tx")).total_cmp(&(a.num("rx") + a.num("tx"))));
    let items: Vec<BarItem> = active
        .iter()
        .map(|p| BarItem {
            label: peer::name(p).to_string(),
            sub: Some(p.s("interface").to_string()),
            lead: Some(ui::c::peer_mark(peer::name(p), &hint(p), peer::online(p), "sm")),
            values: vec![p.num("rx"), p.num("tx")],
        })
        .collect();
    let bars = chart::bar_list(&items, &SERIES, &fmt::bytes, false, "아직 데이터를 주고받은 피어가 없음");
    let ifaces = ifaces
        .iter()
        .map(|itf| {
            let list: Vec<PeerRow> = peers
                .iter()
                .filter(|p| p.s("interface") == itf.s("name"))
                .map(PeerRow::from)
                .collect();
            Iface {
                name: itf.s("name").to_string(),
                running: itf.truthy("running"),
                net: net_for(&addrs, itf.s("name")).to_string(),
                port: itf.s("listen-port").to_string(),
                online: list.iter().filter(|p| p.online).count(),
                peers: list,
            }
        })
        .collect();
    Live {
        on: peers.iter().filter(|p| peer::online(p)).count(),
        total: peers.len(),
        bars,
        ifaces,
    }
    .render()
    .map_err(|e| UiError(format!("템플릿 오류: {e}")))
}

async fn page(ctx: Ctx) -> Page {
    let live = live(&ctx).await?;
    Ok(render(View {
        shell: ctx.shell("/vpn").await,
        live: Raw(live),
    }))
}

async fn live_frag(ctx: Ctx) -> Page {
    let html = live(&ctx).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response())
}

// ---------- 피어 추가 ----------

#[derive(serde::Deserialize)]
struct ItfQuery {
    itf: String,
}

async fn add_dialog(ctx: Ctx, Query(q): Query<ItfQuery>) -> Page {
    let (peers, addrs, dhcpc) = tokio::try_join!(ctx.list("interface/wireguard/peers"), ctx.list("ip/address"), async {
        Ok(ctx.list("ip/dhcp-client").await.unwrap_or_default())
    })?;
    let wan_ip = dhcpc
        .iter()
        .find(|d| d.s("interface") == "ether1")
        .map(|d| d.s("address").split('/').next().unwrap_or("").to_string())
        .unwrap_or_default();
    let next = next_ip(net_for(&addrs, &q.itf), &peers, &q.itf);
    Ok(
        FormDialog::new(&format!("{}에 피어 추가", q.itf), &format!("/vpn/add?itf={}", ui::urlenc(&q.itf)))
            .ok("추가하고 설정 파일 만들기")
            .wide()
            .row(vec![Field::text("name", "이름", "").required(), Field::text("comment", "메모", "")])
            .row(vec![
                Field::text("allowed", "VPN 안에서 쓸 주소", &next).mono().required(),
                Field::text("endpoint", "클라이언트가 접속할 라우터 주소", &wan_ip)
                    .mono()
                    .required(),
            ])
            .field(Field::text("routes", "클라이언트가 VPN으로 보낼 대역 (사무실 내부망)", "192.168.88.0/24").mono())
            .field(Field::text("pubkey", "클라이언트 공개키 (비우면 새로 생성)", "").mono())
            .into_response(),
    )
}

async fn add(ctx: Ctx, Query(q): Query<ItfQuery>, Form(form): Form<HashMap<String, String>>) -> Response {
    let (name, comment, allowed) = (val(&form, "name"), val(&form, "comment"), val(&form, "allowed"));
    let label = format!("{} 피어 추가", if name.is_empty() { &allowed } else { &name });
    let (ifaces, addrs) = match tokio::try_join!(ctx.list("interface/wireguard"), ctx.list("ip/address")) {
        Ok(v) => v,
        Err(e) => return ui::failed(&label, e),
    };
    let Some(itf) = ifaces.iter().find(|i| i.s("name") == q.itf) else {
        return ui::failed(&label, UiError(format!("{} 인터페이스가 없습니다.", q.itf)));
    };
    let pubkey = val(&form, "pubkey");
    let (public, private) = if pubkey.is_empty() {
        crate::ops::wg_keypair()
    } else {
        (pubkey, String::new())
    };
    let body = json!({ "interface": q.itf, "public-key": public, "allowed-address": allowed, "name": name, "comment": comment });
    let id = match ctx.change(Method::PUT, "interface/wireguard/peers", Some(body), &label).await {
        Ok(id) => id,
        Err(e) => return ui::failed(&label, e),
    };
    let text = client_conf(
        &private,
        &allowed,
        net_for(&addrs, &q.itf),
        itf.s("public-key"),
        &val(&form, "endpoint"),
        itf.s("listen-port"),
        &val(&form, "routes"),
    );
    let name = if name.is_empty() { "peer".to_string() } else { name };
    let token = hold(&ctx.sid, &name, &text);
    let html = match (Conf { name, text, token }).render() {
        Ok(h) => h,
        Err(e) => return ui::failed(&label, UiError(format!("템플릿 오류: {e}"))),
    };
    // 알림·새로고침은 그대로 두고, 입력 창 자리에 설정 창을 띄운다.
    let mut r = ui::changed(&label, id);
    *r.body_mut() = Body::from(html);
    let h = r.headers_mut();
    h.insert("hx-retarget", HeaderValue::from_static("#modal"));
    h.insert("hx-reswap", HeaderValue::from_static("innerHTML"));
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

async fn download(ctx: Ctx, Path(token): Path<String>) -> Response {
    let found = {
        let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held.get(&token)
            .filter(|h| h.sid == ctx.sid && h.at.elapsed() < CONF_TTL)
            .map(|h| (h.name.clone(), h.text.clone()))
    };
    let Some((name, text)) = found else {
        return (
            StatusCode::NOT_FOUND,
            "설정 파일이 만료되었습니다. 개인키는 다시 받을 수 없으니 피어를 새로 추가하세요.",
        )
            .into_response();
    };
    let file = file_name(&name);
    let ascii = if file.is_ascii() {
        file.clone()
    } else {
        "wireguard.conf".to_string()
    };
    let disposition = format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{}", ui::urlenc(&file));
    let mut r = text.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&disposition) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    r
}

// ---------- 수정·삭제·켜고 끄기 ----------

fn peer_path(id: &str) -> String {
    format!("interface/wireguard/peers/{id}")
}

async fn edit_dialog(ctx: Ctx, Path(id): Path<String>) -> Page {
    let p = ctx.one(&peer_path(&id)).await?;
    Ok(FormDialog::new(&format!("{} 수정", peer::name(&p)), &format!("/vpn/edit/{id}"))
        .row(vec![
            Field::text("name", "이름", p.s("name")),
            Field::text("comment", "메모", p.s("comment")),
        ])
        .field(Field::text("allowed", "허용 주소", p.s("allowed-address")).mono())
        .into_response())
}

async fn edit(ctx: Ctx, Path(id): Path<String>, Form(form): Form<HashMap<String, String>>) -> Response {
    let p = match ctx.one(&peer_path(&id)).await {
        Ok(p) => p,
        Err(e) => return ui::failed("피어 수정", e),
    };
    let label = format!("{} 수정", peer::name(&p));
    let mut body = Map::new();
    for (field, key) in [("name", "name"), ("comment", "comment"), ("allowed", "allowed-address")] {
        let v = val(&form, field);
        if v != p.s(key) {
            body.insert(key.into(), Value::String(v));
        }
    }
    if body.is_empty() {
        return ui::trigger(json!({ "closeModal": true }));
    }
    let r = ctx.change(Method::PATCH, &peer_path(&id), Some(Value::Object(body)), &label).await;
    ui::done(&label, r)
}

async fn remove(ctx: Ctx, Path(id): Path<String>) -> Response {
    let label = match ctx.one(&peer_path(&id)).await {
        Ok(p) => format!("{} 피어 삭제", peer::name(&p)),
        Err(e) => return ui::failed("피어 삭제", e),
    };
    let r = ctx.change(Method::DELETE, &peer_path(&id), None, &label).await;
    ui::done(&label, r)
}

async fn toggle(ctx: Ctx, Path(id): Path<String>, Form(form): Form<HashMap<String, String>>) -> Response {
    let on = flag(&form, "on");
    let label = match ctx.one(&peer_path(&id)).await {
        Ok(p) => format!("{} {}", peer::name(&p), if on { "사용" } else { "중지" }),
        Err(e) => return ui::failed("피어 사용 설정", e),
    };
    let body = json!({ "disabled": if on { "false" } else { "true" } });
    let r = ctx.change(Method::PATCH, &peer_path(&id), Some(body), &label).await;
    ui::done(&label, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(v: Value) -> Row {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn next_ip_skips_used() {
        let peers = vec![
            row(json!({ "interface": "wg0", "allowed-address": "10.0.0.100/32" })),
            row(json!({ "interface": "wg1", "allowed-address": "10.0.0.101/32" })),
        ];
        assert_eq!(next_ip("10.0.0.1/24", &peers, "wg0"), "10.0.0.101/32");
        assert_eq!(next_ip("", &peers, "wg0"), "");
    }

    #[test]
    fn conf_matches_original_format() {
        let t = client_conf(
            "PRIV",
            "10.0.0.100/32",
            "10.0.0.1/24",
            "SRV",
            "203.0.113.10",
            "51820",
            "192.168.88.0/24",
        );
        assert_eq!(
            t,
            "[Interface]\nPrivateKey = PRIV\nAddress = 10.0.0.100/24\n\n[Peer]\nPublicKey = SRV\nEndpoint = 203.0.113.10:51820\nAllowedIPs = 192.168.88.0/24, 10.0.0.0/24\nPersistentKeepalive = 25\n"
        );
        let t = client_conf("", "10.0.0.100/32", "", "SRV", "x", "1", "");
        assert!(t.contains("PrivateKey = <클라이언트 개인키>") && t.contains("Address = 10.0.0.100/32") && t.contains("AllowedIPs = \n"));
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("김 민수/노트북"), "김_민수_노트북.conf");
        assert_eq!(file_name("node-1.a"), "node-1.a.conf");
    }
}
