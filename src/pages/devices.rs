//! 기기: DHCP 임대 + ARP 로 내부망 기기 목록을 만들고, 이름·고정 IP·인터넷 차단·임대 삭제를 한다.
//! 목록·종류·데이터 사용 상위는 15초마다 조각(#dev-body + OOB #dev-insights, #dev-chips)으로 다시 받는다.

use std::{collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::Query,
    http::{HeaderValue, Method},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};

use crate::{
    AppState,
    model::{
        Row, RowExt,
        device_kind::{self, Kind},
    },
    ui::{
        self, Ctx, Page, Raw, Shell, UiError, chart, fmt,
        form::{Field, FormDialog, val},
        render, urlenc,
    },
};

const BLOCK_LIST: &str = "ui-blocked";
const BLOCK_COMMENT: &str = "ui: 차단된 기기";
const SERIES: [&str; 6] = [
    "var(--chart-1)",
    "var(--chart-2)",
    "var(--chart-3)",
    "var(--chart-4)",
    "var(--chart-5)",
    "var(--chart-6)",
];

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/devices", get(page))
        .route("/devices/frag", get(frag))
        .route("/devices/dialog/rename", get(rename_dialog))
        .route("/devices/dialog/fix", get(fix_dialog))
        .route("/devices/dialog/add", get(add_dialog))
        .route("/devices/rename", post(rename))
        .route("/devices/fix", post(fix))
        .route("/devices/add", post(add))
        .route("/devices/block", post(block))
        .route("/devices/remove", post(remove))
}

/// 기기 하나. 임대가 없고 ARP 에만 있는 기기는 id 가 없다(기기에서 직접 IP 를 설정).
struct Device {
    id: Option<String>,
    name: String,
    host: String,
    ip: String,
    mac: String,
    fixed: bool,
    manual: bool,
    online: bool,
    last_seen: String,
    kind: Kind,
    disabled: bool,
    /// 차단 주소 목록 항목 id.
    blocked: Option<String>,
}

impl Device {
    fn label(&self) -> &str {
        [&self.name, &self.host, &self.ip]
            .into_iter()
            .find(|s| !s.is_empty())
            .map(|s| s.as_str())
            .unwrap_or("")
    }
    /// 이름 또는 호스트명. 둘 다 없으면 "".
    fn shown(&self) -> &str {
        if self.name.is_empty() { &self.host } else { &self.name }
    }
    fn is_blocked(&self) -> bool {
        self.blocked.is_some()
    }
    /// 이름 줄 아래 "종류 · 호스트명".
    fn sub(&self) -> String {
        if !self.name.is_empty() && !self.host.is_empty() {
            format!("{} · {}", self.kind.label(), self.host)
        } else {
            self.kind.label().to_string()
        }
    }
    fn seen(&self) -> String {
        if !self.last_seen.is_empty() {
            fmt::ago(&self.last_seen)
        } else if self.online {
            "지금".into()
        } else {
            "—".into()
        }
    }
    fn id_q(&self) -> String {
        urlenc(self.id.as_deref().unwrap_or(""))
    }
    fn block_title(&self) -> String {
        format!("{} 인터넷 차단", self.label())
    }
    fn block_message(&self) -> String {
        format!("{}에서 나가는 새 연결을 모두 막습니다.", self.ip)
    }
    fn remove_title(&self) -> String {
        format!("{} 임대 삭제", self.label())
    }
    fn block_vals(&self) -> String {
        json!({ "ip": self.ip, "label": self.label(), "entry": self.blocked.as_deref().unwrap_or("") }).to_string()
    }
    fn remove_vals(&self) -> String {
        json!({ "id": self.id.as_deref().unwrap_or(""), "label": self.label() }).to_string()
    }
}

fn devices(leases: &[Row], arp: &[Row], blocked_list: &[Row]) -> Vec<Device> {
    let arp_by_mac: HashMap<&str, &Row> = arp
        .iter()
        .filter(|a| !a.s("mac-address").is_empty())
        .map(|a| (a.s("mac-address"), a))
        .collect();
    let blocked: HashMap<&str, &str> = blocked_list.iter().map(|a| (a.s("address"), a.id())).collect();
    let blocked_of = |ip: &str| blocked.get(ip).map(|s| s.to_string());
    let mut list: Vec<Device> = leases
        .iter()
        .map(|l| {
            let a = arp_by_mac.get(l.s("mac-address"));
            let ip = [l.s("active-address"), l.s("address")]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or("")
                .to_string();
            Device {
                id: Some(l.id().to_string()),
                name: l.s("comment").to_string(),
                host: l.s("host-name").to_string(),
                mac: l.s("mac-address").to_string(),
                fixed: !l.truthy("dynamic"),
                manual: false,
                online: l.s("status") == "bound" && a.is_none_or(|a| a.truthy("complete")),
                kind: device_kind::guess(&[l.s("comment"), l.s("host-name"), l.s("class-id")]),
                last_seen: l.s("last-seen").to_string(),
                disabled: l.truthy("disabled"),
                blocked: blocked_of(&ip),
                ip,
            }
        })
        .collect();
    let seen: std::collections::HashSet<&str> = leases.iter().map(|l| l.s("mac-address")).collect();
    for a in arp {
        let mac = a.s("mac-address");
        if a.s("interface") != "bridge" || mac.is_empty() || seen.contains(mac) || !a.truthy("complete") {
            continue;
        }
        list.push(Device {
            id: None,
            kind: device_kind::guess(&[a.s("comment")]),
            name: a.s("comment").to_string(),
            host: String::new(),
            ip: a.s("address").to_string(),
            mac: mac.to_string(),
            fixed: false,
            manual: true,
            online: true,
            last_seen: String::new(),
            disabled: false,
            blocked: blocked_of(a.s("address")),
        });
    }
    list.sort_by(|x, y| y.online.cmp(&x.online).then(fmt::ip_num(&x.ip).cmp(&fmt::ip_num(&y.ip))));
    list
}

/// 필터 칩.
struct Chip {
    key: &'static str,
    label: &'static str,
    icon: &'static str,
    count: usize,
    on: bool,
    href: String,
}

/// 기기 종류 범례 한 줄.
struct KindPart {
    label: String,
    value: usize,
    color: &'static str,
    icon: &'static str,
}

#[derive(Template)]
#[template(path = "pages/devices_insights.html")]
struct Insights {
    oob: bool,
    total: usize,
    segbar: Raw,
    parts: Vec<KindPart>,
    usage: Raw,
}

#[derive(Template)]
#[template(path = "pages/devices_chips.html")]
struct Chips {
    oob: bool,
    chips: Vec<Chip>,
}

#[derive(Template)]
#[template(path = "pages/devices_table.html")]
struct Table {
    rows: Vec<Device>,
}

#[derive(Template)]
#[template(path = "pages/devices.html")]
struct View {
    shell: Shell,
    online: usize,
    f: String,
    q: String,
    insights: Raw,
    chips: Raw,
    table: Raw,
}

#[derive(serde::Deserialize, Default)]
struct Params {
    #[serde(default)]
    f: String,
    #[serde(default)]
    q: String,
}

impl Params {
    fn filter(&self) -> &str {
        match self.f.as_str() {
            "online" | "fixed" | "blocked" => &self.f,
            _ => "all",
        }
    }
}

/// 지금 화면 주소(필터·검색어 포함).
fn url_of(f: &str, q: &str) -> String {
    let mut qs = Vec::new();
    if f != "all" {
        qs.push(format!("f={f}"));
    }
    if !q.is_empty() {
        qs.push(format!("q={}", urlenc(q)));
    }
    if qs.is_empty() {
        "/devices".into()
    } else {
        format!("/devices?{}", qs.join("&"))
    }
}

struct Data {
    devices: Vec<Device>,
    conns: Vec<Row>,
}

async fn load(ctx: &Ctx) -> Result<Data, UiError> {
    let blocked_path = format!("ip/firewall/address-list?list={BLOCK_LIST}");
    // 차단 목록·연결은 못 받아도 빈 목록으로 그린다.
    let (main, blocked, conns) = tokio::join!(
        async { tokio::try_join!(ctx.list("ip/dhcp-server/lease"), ctx.list("ip/arp")) },
        ctx.list(&blocked_path),
        ctx.list("ip/firewall/connection"),
    );
    let (leases, arp) = main?;
    let devices = devices(&leases, &arp, &blocked.unwrap_or_default());
    Ok(Data {
        devices,
        conns: conns.unwrap_or_default(),
    })
}

fn insights(d: &Data, oob: bool) -> Result<String, UiError> {
    // 종류별 대수(처음 나온 순서를 유지한 채 많은 순).
    let mut kinds: Vec<(Kind, usize)> = Vec::new();
    for dev in &d.devices {
        match kinds.iter_mut().find(|k| k.0 == dev.kind) {
            Some(k) => k.1 += 1,
            None => kinds.push((dev.kind, 1)),
        }
    }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    let mut parts: Vec<KindPart> = kinds
        .iter()
        .take(5)
        .enumerate()
        .map(|(i, (k, n))| KindPart {
            label: k.label().to_string(),
            value: *n,
            color: SERIES[i],
            icon: k.icon(),
        })
        .collect();
    let rest: usize = kinds.iter().skip(5).map(|k| k.1).sum();
    if rest > 0 {
        parts.push(KindPart {
            label: "기타".into(),
            value: rest,
            color: "var(--chart-neutral)",
            icon: Kind::Unknown.icon(),
        });
    }
    let seg: Vec<(String, f64, String)> = parts
        .iter()
        .map(|p| (p.label.clone(), p.value as f64, p.color.to_string()))
        .collect();

    // 데이터 사용 상위: 지금 열린 연결의 주고받은 바이트를 내부 IP 별로 더한다.
    let mut by_ip: Vec<(String, usize, f64)> = Vec::new();
    for c in &d.conns {
        let ip = c.s("src-address").split(':').next().unwrap_or("");
        if !ip.starts_with("192.168.") {
            continue;
        }
        let b = c.num("orig-bytes") + c.num("repl-bytes");
        match by_ip.iter_mut().find(|x| x.0 == ip) {
            Some(x) => {
                x.1 += 1;
                x.2 += b;
            }
            None => by_ip.push((ip.to_string(), 1, b)),
        }
    }
    by_ip.sort_by(|a, b| b.2.total_cmp(&a.2));
    let items: Vec<chart::BarItem> = by_ip
        .iter()
        .take(6)
        .map(|(ip, n, bytes)| {
            let dev = d.devices.iter().find(|x| &x.ip == ip);
            let is_self = ip.ends_with(".1");
            chart::BarItem {
                label: match dev {
                    Some(dev) => dev.label().to_string(),
                    None if is_self => "라우터".into(),
                    None => ip.clone(),
                },
                sub: Some(format!("{ip} · 연결 {n}개")),
                lead: match dev {
                    Some(dev) => Some(ui::c::device_icon(dev.kind, dev.online, false, "sm")),
                    None if is_self => Some(ui::c::device_icon(Kind::Network, true, false, "sm")),
                    None => None,
                },
                values: vec![*bytes],
            }
        })
        .collect();
    Insights {
        oob,
        total: d.devices.len(),
        segbar: ui::c::segbar(&seg),
        parts,
        usage: chart::bar_list(
            &items,
            &[("주고받은 데이터", SERIES[0])],
            &fmt::bytes,
            false,
            "연결 정보를 불러오는 중",
        ),
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

fn chips(d: &Data, p: &Params, oob: bool) -> Result<String, UiError> {
    let ds = &d.devices;
    let defs: [(&str, &str, &str, usize); 4] = [
        ("all", "전체", "rows-3", ds.len()),
        ("online", "접속 중", "wifi", ds.iter().filter(|x| x.online).count()),
        ("fixed", "고정 IP", "pin", ds.iter().filter(|x| x.fixed).count()),
        ("blocked", "차단됨", "ban", ds.iter().filter(|x| x.is_blocked()).count()),
    ];
    Chips {
        oob,
        chips: defs
            .into_iter()
            .map(|(key, label, icon, count)| Chip {
                key,
                label,
                icon,
                count,
                on: p.filter() == key,
                href: url_of(key, &p.q),
            })
            .collect(),
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

fn table(d: Data, p: &Params) -> Result<String, UiError> {
    let f = p.filter();
    let q = p.q.to_lowercase();
    let rows = d
        .devices
        .into_iter()
        .filter(|x| match f {
            "online" => x.online,
            "fixed" => x.fixed,
            "blocked" => x.is_blocked(),
            _ => true,
        })
        .filter(|x| q.is_empty() || format!("{} {} {} {}", x.name, x.host, x.ip, x.mac).to_lowercase().contains(&q))
        .collect();
    Table { rows }.render().map_err(|e| UiError(e.to_string()))
}

async fn page(ctx: Ctx, Query(p): Query<Params>) -> Page {
    let (shell, data) = tokio::join!(ctx.shell("/devices"), load(&ctx));
    let data = data?;
    let online = data.devices.iter().filter(|d| d.online).count();
    let insights = insights(&data, false)?;
    let chips = chips(&data, &p, false)?;
    Ok(render(View {
        shell,
        online,
        f: p.filter().to_string(),
        q: p.q.clone(),
        insights: Raw(insights),
        chips: Raw(chips),
        table: Raw(table(data, &p)?),
    }))
}

/// 자동 갱신·검색 조각: 표 + (OOB) 종류·사용량 + 필터 칩. 주소창도 지금 필터·검색어로 맞춘다.
async fn frag(ctx: Ctx, Query(p): Query<Params>) -> Result<Response, UiError> {
    let data = load(&ctx).await?;
    let html = format!("{}{}{}", chips(&data, &p, true)?, insights(&data, true)?, table(data, &p)?);
    let mut r = ([(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response();
    if let Ok(v) = HeaderValue::from_str(&url_of(p.filter(), &p.q)) {
        r.headers_mut().insert("hx-replace-url", v);
    }
    Ok(r)
}

// ---------- 동작 ----------

#[derive(serde::Deserialize)]
struct IdQ {
    id: String,
}

async fn lease(ctx: &Ctx, id: &str) -> Result<Row, UiError> {
    ctx.one(&format!("ip/dhcp-server/lease/{id}")).await
}

fn lease_label(l: &Row) -> String {
    let ip = [l.s("active-address"), l.s("address")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("");
    [l.s("comment"), l.s("host-name"), ip]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

fn lease_ip(l: &Row) -> &str {
    [l.s("active-address"), l.s("address")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("")
}

/// 동적 임대면 고정으로 바꾸고, 고정 임대의 id 를 돌려준다.
async fn ensure_static(ctx: &Ctx, l: &Row) -> Result<String, UiError> {
    if !l.truthy("dynamic") {
        return Ok(l.id().to_string());
    }
    ctx.cmd("ip/dhcp-server/lease/make-static", json!({ ".id": l.id() })).await?;
    let fresh = ctx
        .list(&format!("ip/dhcp-server/lease?mac-address={}", urlenc(l.s("mac-address"))))
        .await?;
    fresh
        .iter()
        .find(|x| !x.truthy("dynamic"))
        .or(fresh.first())
        .map(|x| x.id().to_string())
        .ok_or_else(|| UiError("임대를 찾을 수 없습니다.".into()))
}

fn dialog_err(e: UiError) -> Response {
    ui::toast("bad", "불러오기 실패", Some(&e.0))
}

async fn rename_dialog(ctx: Ctx, Query(q): Query<IdQ>) -> Response {
    let l = match lease(&ctx, &q.id).await {
        Ok(l) => l,
        Err(e) => return dialog_err(e),
    };
    let name = if l.s("comment").is_empty() {
        l.s("host-name")
    } else {
        l.s("comment")
    };
    FormDialog::new(
        &format!("{} 이름 바꾸기", lease_label(&l)),
        &format!("/devices/rename?id={}", urlenc(&q.id)),
    )
    .description(&format!("{} · {}", lease_ip(&l), l.s("mac-address")))
    .field(Field::text("name", "이름", name))
    .into_response()
}

async fn rename(ctx: Ctx, Query(q): Query<IdQ>, Form(form): Form<HashMap<String, String>>) -> Response {
    let r = async {
        let l = lease(&ctx, &q.id).await?;
        let label = format!("{} 이름 변경", lease_label(&l));
        let id = ensure_static(&ctx, &l).await?;
        let path = format!("ip/dhcp-server/lease/{id}");
        Ok::<_, UiError>((
            label.clone(),
            ctx.change(Method::PATCH, &path, Some(json!({ "comment": val(&form, "name") })), &label)
                .await,
        ))
    }
    .await;
    match r {
        Ok((label, r)) => ui::done(&label, r),
        Err(e) => ui::failed("이름 변경", e),
    }
}

async fn fix_dialog(ctx: Ctx, Query(q): Query<IdQ>) -> Response {
    let l = match lease(&ctx, &q.id).await {
        Ok(l) => l,
        Err(e) => return dialog_err(e),
    };
    FormDialog::new(
        &format!("{} 고정 IP", lease_label(&l)),
        &format!("/devices/fix?id={}", urlenc(&q.id)),
    )
    .description(&format!("MAC {} · 지금 {}", l.s("mac-address"), lease_ip(&l)))
    .ok("고정")
    .field(Field::text("address", "항상 받을 IP 주소", lease_ip(&l)).mono())
    .into_response()
}

async fn fix(ctx: Ctx, Query(q): Query<IdQ>, Form(form): Form<HashMap<String, String>>) -> Response {
    let address = val(&form, "address");
    let r = async {
        let l = lease(&ctx, &q.id).await?;
        let label = format!("{} IP {address} 고정", lease_label(&l));
        let comment = if l.s("comment").is_empty() {
            l.s("host-name")
        } else {
            l.s("comment")
        }
        .to_string();
        let id = ensure_static(&ctx, &l).await?;
        let path = format!("ip/dhcp-server/lease/{id}");
        let body = json!({ "address": address, "comment": comment });
        Ok::<_, UiError>((label.clone(), ctx.change(Method::PATCH, &path, Some(body), &label).await))
    }
    .await;
    match r {
        Ok((label, r)) => ui::done(&label, r),
        Err(e) => ui::failed("IP 고정", e),
    }
}

async fn add_dialog(ctx: Ctx) -> Response {
    let (data, servers) = tokio::join!(load(&ctx), ctx.list("ip/dhcp-server"));
    let data = match data {
        Ok(d) => d,
        Err(e) => return dialog_err(e),
    };
    let servers = servers.unwrap_or_default();
    let suggestions = data
        .devices
        .iter()
        .filter(|d| !d.fixed && !d.mac.is_empty())
        .map(|d| {
            let who = [&d.name, &d.host]
                .into_iter()
                .find(|s| !s.is_empty())
                .map(|s| s.as_str())
                .unwrap_or("이름 없음");
            let comment = if d.name.is_empty() { &d.host } else { &d.name };
            (
                d.mac.clone(),
                format!("{who} · 지금 {}", d.ip),
                vec![("address".to_string(), d.ip.clone()), ("comment".to_string(), comment.clone())],
            )
        })
        .collect();
    let mut dlg = FormDialog::new("고정 IP 예약", "/devices/add")
        .description("기기가 항상 같은 IP를 받게 합니다")
        .ok("예약")
        .field(
            Field::text("mac", "MAC 주소", "")
                .placeholder("AA:BB:CC:DD:EE:FF")
                .mono()
                .required()
                .suggest(suggestions),
        )
        .row(vec![
            Field::text("address", "줄 IP 주소", "")
                .placeholder("192.168.88.50")
                .mono()
                .required(),
            Field::text("comment", "이름", ""),
        ]);
    if servers.len() > 1 {
        let opts = servers.iter().map(|s| (s.s("name").to_string(), s.s("name").to_string())).collect();
        dlg = dlg.field(Field::select("server", "DHCP 서버", servers[0].s("name"), opts));
    }
    dlg.into_response()
}

async fn add(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let mac = val(&form, "mac").to_uppercase();
    let address = val(&form, "address");
    let comment = val(&form, "comment");
    let label = format!("{} 고정 IP 예약", if comment.is_empty() { &address } else { &comment });
    if mac.is_empty() || address.is_empty() {
        return ui::failed(&label, UiError("MAC 주소와 IP 주소를 입력하세요.".into()));
    }
    let (data, servers) = tokio::join!(load(&ctx), ctx.list("ip/dhcp-server"));
    let known_host = data
        .ok()
        .and_then(|d| d.devices.into_iter().find(|x| x.mac == mac).map(|x| x.host))
        .unwrap_or_default();
    let mut server = val(&form, "server");
    if server.is_empty() {
        server = servers
            .ok()
            .and_then(|s| s.first().map(|x| x.s("name").to_string()))
            .unwrap_or_default();
    }
    let mut body = json!({
        "mac-address": mac,
        "address": address,
        "comment": if comment.is_empty() { known_host } else { comment.clone() },
    });
    if !server.is_empty() {
        body["server"] = Value::String(server);
    }
    ui::done(&label, ctx.change(Method::PUT, "ip/dhcp-server/lease", Some(body), &label).await)
}

/// 차단 주소 목록에서 나가는 연결을 버리는 forward 규칙이 없으면 맨 앞 forward 규칙 앞에 만든다.
async fn ensure_block_rule(ctx: &Ctx) -> Result<(), UiError> {
    let rules = ctx.list("ip/firewall/filter").await?;
    if rules.iter().any(|r| r.s("comment") == BLOCK_COMMENT) {
        return Ok(());
    }
    let mut body = json!({ "chain": "forward", "action": "drop", "src-address-list": BLOCK_LIST, "comment": BLOCK_COMMENT });
    if let Some(first) = rules.iter().find(|r| r.s("chain") == "forward" && !r.truthy("dynamic")) {
        body["place-before"] = Value::String(first.id().to_string());
    }
    ctx.change(Method::PUT, "ip/firewall/filter", Some(body), "차단 규칙 생성").await?;
    Ok(())
}

async fn block(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let (ip, who, entry) = (val(&form, "ip"), val(&form, "label"), val(&form, "entry"));
    if !entry.is_empty() {
        let label = format!("{who} 차단 해제");
        let path = format!("ip/firewall/address-list/{entry}");
        return ui::done(&label, ctx.change(Method::DELETE, &path, None, &label).await);
    }
    let label = format!("{who} 차단");
    if let Err(e) = ensure_block_rule(&ctx).await {
        return ui::failed(&label, e);
    }
    let body = json!({ "list": BLOCK_LIST, "address": ip, "comment": who });
    ui::done(
        &label,
        ctx.change(Method::PUT, "ip/firewall/address-list", Some(body), &label).await,
    )
}

async fn remove(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let label = format!("{} 임대 삭제", val(&form, "label"));
    let path = format!("ip/dhcp-server/lease/{}", val(&form, "id"));
    ui::done(&label, ctx.change(Method::DELETE, &path, None, &label).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(v: Value) -> Row {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn builds_device_list() {
        let leases = [
            row(
                json!({".id":"*1","address":"192.168.88.20","mac-address":"AA:01","host-name":"Galaxy-S24","status":"bound","dynamic":"true"}),
            ),
            row(
                json!({".id":"*2","address":"192.168.88.5","mac-address":"AA:02","comment":"빌드 서버","host-name":"macmini","status":"waiting","dynamic":"false"}),
            ),
        ];
        let arp = [
            row(json!({"address":"192.168.88.20","mac-address":"AA:01","interface":"bridge","complete":"true"})),
            row(json!({"address":"192.168.88.30","mac-address":"AA:03","interface":"bridge","complete":"true","comment":"office-switch"})),
            row(json!({"address":"192.168.88.31","mac-address":"AA:04","interface":"bridge","complete":"false"})),
        ];
        let blocked = [row(json!({".id":"*B","address":"192.168.88.30"}))];
        let d = devices(&leases, &arp, &blocked);
        assert_eq!(d.len(), 3);
        assert_eq!((d[0].ip.as_str(), d[0].online, d[0].kind), ("192.168.88.20", true, Kind::Phone));
        assert_eq!(
            (d[1].label(), d[1].manual, d[1].blocked.as_deref()),
            ("office-switch", true, Some("*B"))
        );
        assert_eq!((d[2].label(), d[2].fixed, d[2].online), ("빌드 서버", true, false));
        assert_eq!(d[2].sub(), "서버·미니PC · macmini");
        assert_eq!(url_of("fixed", "a b"), "/devices?f=fixed&q=a%20b");
    }
}
