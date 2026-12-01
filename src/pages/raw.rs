//! 고급 설정: RouterOS 의 모든 설정 메뉴를 한국어 해석과 함께 보고 하나하나 고친다.
//! - `/raw` 메뉴 목록(검색), `/raw?path=...` 메뉴 하나(목록 표 또는 단일 설정),
//!   `/raw?path=...&id=...` 기록 편집 창, `/raw?path=...&add=1` 추가 창. 편집 창도 같은 페이지에 그려 바로 링크할 수 있다.
//! - 저장은 바뀐 필드만 보낸다(목록 PATCH, 단일 설정 POST .../set, 추가 PUT).
//! - 필드 해석은 `model::schema`, 바뀜 표시·선택지 설명 같은 화면 안 동작은 assets/js/pages/raw.js.

use std::{collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::Query,
    http::{HeaderValue, Method},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    AppState,
    model::{
        Row, RowExt,
        schema::{self, Kind, MENUS, Menu, SECTION_ORDER, Section},
        truthy,
    },
    ui::{self, Ctx, Page, Raw, Shell, UiError, c, esc, fmt, render, urlenc},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/raw", get(page))
        .route("/raw/save", post(save))
        .route("/raw/delete", post(delete))
        .route("/raw/toggle", post(toggle))
        .route("/raw/field", post(field))
}

// ---------- 공통 ----------

fn name_of(r: &Row) -> String {
    ["comment", "name", "address", ".id"]
        .iter()
        .map(|k| r.s(k))
        .find(|v| !v.is_empty())
        .unwrap_or("")
        .to_string()
}

/// 문자열로 바꾼 값(라우터 값은 거의 문자열이지만 아닌 것도 있다).
fn sval(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

const ADDR_KEYS: &[&str] = &[
    "src-address",
    "dst-address",
    "address",
    "to-addresses",
    "reply-src-address",
    "reply-dst-address",
    "active-address",
];

fn group_icon(g: &str) -> &'static str {
    match g {
        "인터페이스" => "cable",
        "VPN" => "waypoints",
        "주소·경로" => "route",
        "DHCP" => "network",
        "DNS" => "globe",
        "방화벽" => "shield",
        "서비스" => "server",
        "시스템" => "settings-2",
        _ => "wrench",
    }
}

fn menu_icon(path: &str, group: &str) -> &'static str {
    match path {
        "interface" => "cable",
        "interface/ethernet" => "ethernet-port",
        "interface/bridge" | "interface/bridge/port" => "combine",
        "interface/vlan" | "interface/macvlan" => "layers",
        "interface/list" | "interface/list/member" => "list-tree",
        "interface/wireguard" => "waypoints",
        "interface/wireguard/peers" => "users",
        "ip/address" => "map-pin",
        "ip/route" => "route",
        "routing/table" => "table-properties",
        "routing/rule" => "git-branch",
        "ip/arp" => "arrow-left-right",
        "ip/neighbor" => "radar",
        "ip/settings" => "sliders-horizontal",
        "ip/dhcp-client" => "download",
        "ip/dhcp-server" => "upload",
        "ip/dhcp-server/lease" => "monitor",
        "ip/dhcp-server/network" => "network",
        "ip/pool" => "boxes",
        "ip/dns" => "globe",
        "ip/dns/static" => "book-marked",
        "ip/firewall/filter" => "shield-check",
        "ip/firewall/nat" => "shuffle",
        "ip/firewall/mangle" => "tag",
        "ip/firewall/raw" => "shield-alert",
        "ip/firewall/address-list" => "list-checks",
        "ip/firewall/connection" => "activity",
        "ip/service" => "key-round",
        "ip/cloud" => "cloud",
        "ip/upnp" => "plug",
        "tool/netwatch" => "radar",
        "queue/simple" => "gauge",
        "system/identity" => "tag",
        "system/clock" => "clock",
        "system/ntp/client" => "timer",
        "system/scheduler" => "calendar-clock",
        "system/script" => "file-code-2",
        "system/package" => "package",
        "user" => "user",
        "user/group" => "users",
        "file" => "file-archive",
        _ => group_icon(group),
    }
}

fn href(path: &str, extra: &[(&str, &str)]) -> String {
    let mut s = format!("/raw?path={}", urlenc(path));
    for (k, v) in extra {
        if !v.is_empty() {
            s.push_str(&format!("&{k}={}", urlenc(v)));
        }
    }
    s
}

/// 입력 후보로 쓰는 라우터 실시간 값.
#[derive(Default)]
struct FieldCtx {
    ifaces: Vec<String>,
    iface_lists: Vec<String>,
    addr_lists: Vec<String>,
}

async fn field_ctx(ctx: &Ctx) -> FieldCtx {
    let (i, l, a) = tokio::join!(
        ctx.list("interface"),
        ctx.list("interface/list"),
        ctx.list("ip/firewall/address-list")
    );
    let names = |r: Result<Vec<Row>, UiError>, k: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for x in r.unwrap_or_default() {
            let v = x.s(k).to_string();
            if !v.is_empty() && !out.contains(&v) {
                out.push(v);
            }
        }
        out
    };
    FieldCtx {
        ifaces: names(i, "name"),
        iface_lists: names(l, "name"),
        addr_lists: names(a, "list"),
    }
}

/// IP → 이름(DHCP 임대 메모·호스트 이름, VPN 피어 이름).
async fn ip_names(ctx: &Ctx) -> HashMap<String, String> {
    let (leases, peers) = tokio::join!(ctx.list("ip/dhcp-server/lease"), ctx.list("interface/wireguard/peers"));
    let mut m = HashMap::new();
    for l in leases.unwrap_or_default() {
        let n = if l.s("comment").is_empty() {
            l.s("host-name")
        } else {
            l.s("comment")
        };
        if !n.is_empty() {
            let ip = if l.s("active-address").is_empty() {
                l.s("address")
            } else {
                l.s("active-address")
            };
            m.insert(ip.to_string(), n.to_string());
        }
    }
    for p in peers.unwrap_or_default() {
        let n = if p.s("name").is_empty() { p.s("comment") } else { p.s("name") };
        if !n.is_empty() {
            m.insert(p.s("allowed-address").split('/').next().unwrap_or("").to_string(), n.to_string());
        }
    }
    m
}

// ---------- 필드 편집 한 줄 ----------

struct OptV {
    value: String,
    label: String,
    desc: String,
    selected: bool,
}

/// 편집 창의 필드 한 줄.
#[derive(Template)]
#[template(path = "pages/raw_field.html")]
struct FieldRowT {
    key: String,
    id: String,
    label: String,
    hint: String,
    rank: usize,
    /// 원래 값. 새로 끼워 넣은 필드는 None.
    orig: Option<String>,
    value: String,
    kind: &'static str,
    plain: bool,
    options: Vec<OptV>,
    neg: bool,
    suggestions: Vec<String>,
    dur: String,
    removable: bool,
    /// 읽기 전용 창에서 값만 보여 줄 때.
    show: Option<String>,
}

impl FieldRowT {
    fn new(key: &str, orig: Option<&str>, value: &str, fc: &FieldCtx, removable: bool) -> Self {
        let def = schema::field_def(key);
        let kind = if key == "disabled" {
            None
        } else {
            Some(schema::control_kind(key, orig, value))
        };
        let mut options = Vec::new();
        let mut neg = false;
        let kind_s = match kind {
            None => "disabled",
            Some(Kind::Bool) => "bool",
            Some(Kind::Flags) if !def.options.is_empty() => {
                neg = value.starts_with('!');
                let set: Vec<&str> = value
                    .trim_start_matches('!')
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect();
                options = def
                    .options
                    .iter()
                    .map(|(v, l, d)| OptV {
                        value: v.to_string(),
                        label: l.to_string(),
                        desc: d.to_string(),
                        selected: set.contains(v),
                    })
                    .collect();
                "flags"
            }
            Some(Kind::Enum) if !def.options.is_empty() => {
                options = def
                    .options
                    .iter()
                    .map(|(v, l, d)| OptV {
                        value: v.to_string(),
                        label: l.to_string(),
                        desc: d.to_string(),
                        selected: *v == value,
                    })
                    .collect();
                if !value.is_empty() && !options.iter().any(|o| o.value == value) {
                    options.push(OptV {
                        value: value.into(),
                        label: value.into(),
                        desc: String::new(),
                        selected: true,
                    });
                }
                if value.is_empty() && !options.iter().any(|o| o.value.is_empty()) {
                    // 원본의 "선택" 자리표시. 고르지 않으면 빈 값 그대로.
                    options.insert(
                        0,
                        OptV {
                            value: String::new(),
                            label: "선택".into(),
                            desc: String::new(),
                            selected: true,
                        },
                    );
                }
                "enum"
            }
            Some(Kind::Longtext) => "longtext",
            Some(Kind::Secret) => "secret",
            _ => "text",
        };
        let suggestions = match kind {
            Some(Kind::Iface) => fc.ifaces.clone(),
            Some(Kind::IfaceList) => fc.iface_lists.clone(),
            Some(Kind::AddrList) => fc.addr_lists.clone(),
            _ => Vec::new(),
        };
        FieldRowT {
            key: key.into(),
            id: format!("fe_{key}"),
            label: def.label.into_owned(),
            hint: schema::hint_of(key).unwrap_or("").into(),
            rank: schema::field_rank(key),
            orig: orig.map(str::to_string),
            value: value.into(),
            kind: kind_s,
            plain: schema::is_plain_text(key),
            options,
            neg,
            suggestions,
            dur: schema::duration_ko(value).unwrap_or_default(),
            removable,
            show: None,
        }
    }

    fn readonly(key: &str, v: &str) -> Self {
        let mut r = FieldRowT::new(key, Some(v), v, &FieldCtx::default(), false);
        let d = schema::display_value(key, v);
        r.show = Some(if d.is_empty() { "—".into() } else { d });
        r
    }

    fn html(&self) -> Raw {
        Raw(self.render().unwrap_or_default())
    }

    fn is_on(&self) -> bool {
        if self.kind == "disabled" {
            !(self.value == "true" || self.value == "yes")
        } else {
            self.value == "true" || self.value == "yes"
        }
    }

    /// 고른 선택지 설명(flags). 아무것도 안 골랐으면 안내 문구.
    fn flags_summary(&self) -> String {
        let on: Vec<String> = self
            .options
            .iter()
            .filter(|o| o.selected)
            .map(|o| {
                if o.desc.is_empty() {
                    o.label.clone()
                } else {
                    format!("{}: {}", o.label, o.desc)
                }
            })
            .collect();
        let body = if on.is_empty() {
            "아무것도 고르지 않으면 상태를 가리지 않음".to_string()
        } else {
            on.join(" / ")
        };
        if self.neg { format!("반대로 적용(!) · {body}") } else { body }
    }

    fn enum_desc(&self) -> String {
        self.options.iter().find(|o| o.selected).map(|o| o.desc.clone()).unwrap_or_default()
    }
}

/// 상태(읽기 전용) 한 줄.
struct StatusRow {
    key: String,
    label: String,
    value: String,
    dur: String,
}

impl StatusRow {
    fn new(k: &str, v: &str) -> Self {
        let d = schema::display_value(k, v);
        StatusRow {
            key: k.into(),
            label: schema::label(k).into_owned(),
            value: if d.is_empty() { "—".into() } else { d },
            dur: schema::duration_ko(v).unwrap_or_default(),
        }
    }
}

/// "설정 항목 추가" 선택 상자.
#[derive(Template)]
#[template(path = "pages/raw_picker.html")]
struct Picker {
    oob: bool,
    groups: Vec<(&'static str, Vec<(String, String)>)>,
}

impl Picker {
    fn new(path: &str, present: &[String], sample: &[String], oob: bool) -> Self {
        let cands = schema::candidate_keys(path, present, sample);
        let groups = schema::group_by_section(&cands)
            .into_iter()
            .map(|(s, ks)| (s.title(), ks.into_iter().map(|k| (schema::label(&k).into_owned(), k)).collect()))
            .collect();
        Picker { oob, groups }
    }
    fn html(&self) -> Raw {
        Raw(self.render().unwrap_or_default())
    }
}

/// 묶음별 편집 필드(빈 묶음도 그려 두고 CSS 로 숨긴다. 필드를 끼워 넣을 자리).
struct Sections {
    sections: Vec<(Section, Vec<FieldRowT>)>,
    status: Vec<StatusRow>,
    picker: Option<Picker>,
}

impl Sections {
    fn new(rows: Vec<FieldRowT>, status: Vec<StatusRow>, picker: Option<Picker>) -> Self {
        let mut rows = rows;
        rows.sort_by_key(|r| r.rank);
        let mut sections: Vec<(Section, Vec<FieldRowT>)> = SECTION_ORDER
            .iter()
            .filter(|s| **s != Section::Status)
            .map(|s| (*s, Vec::new()))
            .collect();
        for r in rows {
            let s = schema::section_of(&r.key);
            if let Some(slot) = sections.iter_mut().find(|(x, _)| *x == s) {
                slot.1.push(r);
            }
        }
        Sections { sections, status, picker }
    }
}

// ---------- 화면 ----------

#[derive(Deserialize, Default)]
struct Q {
    #[serde(default)]
    path: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    add: String,
    #[serde(default)]
    q: String,
}

struct CatItem {
    path: &'static str,
    title: &'static str,
    hint: &'static str,
    icon: &'static str,
    readonly: bool,
}

struct Catalog {
    q: String,
    groups: Vec<(&'static str, &'static str, Vec<CatItem>)>,
}

struct Cell {
    html: Raw,
    title: String,
}

struct ListRow {
    href: String,
    disabled: bool,
    cells: Vec<Cell>,
    toggle: Option<Raw>,
}

struct ListV {
    q: String,
    count: String,
    cols: Vec<String>,
    rows: Vec<ListRow>,
    has_toggle: bool,
    can_add: bool,
    add_href: String,
    empty: &'static str,
}

struct Sheet {
    title: String,
    dynamic: bool,
    disabled: bool,
    ro: bool,
    is_new: bool,
    id: String,
    name: String,
    close_href: String,
    reset_href: String,
    ro_rows: Vec<FieldRowT>,
    form: Sections,
}

struct MenuView {
    path: String,
    self_href: String,
    menu: Menu,
    icon: &'static str,
    hint: &'static str,
    error: Option<String>,
    single: Option<Sections>,
    list: Option<ListV>,
    sheet: Option<Sheet>,
}

#[derive(Template)]
#[template(path = "pages/raw.html")]
struct View {
    shell: Shell,
    catalog: Option<Catalog>,
    view: Option<MenuView>,
}

fn catalog(q: &str) -> Catalog {
    let ql = q.to_lowercase();
    let mut groups: Vec<(&'static str, &'static str, Vec<CatItem>)> = Vec::new();
    for m in MENUS {
        let hint = schema::menu_hint(m.path).unwrap_or("");
        if !q.is_empty() && !format!("{} {} {} {}", m.title, m.path, m.group, hint).to_lowercase().contains(&ql) {
            continue;
        }
        let item = CatItem {
            path: m.path,
            title: m.title,
            hint,
            icon: menu_icon(m.path, m.group),
            readonly: m.readonly,
        };
        match groups.iter_mut().find(|g| g.0 == m.group) {
            Some(g) => g.2.push(item),
            None => groups.push((m.group, group_icon(m.group), vec![item])),
        }
    }
    Catalog { q: q.into(), groups }
}

fn cell(k: &str, v: &str, names: &HashMap<String, String>) -> Raw {
    if v.is_empty() {
        return Raw(r#"<span class="text-faint">—</span>"#.into());
    }
    if ADDR_KEYS.contains(&k) {
        let ip = v.split(':').next().unwrap_or("").split('/').next().unwrap_or("");
        let name = names
            .get(ip)
            .map(|n| format!(r#"<span class="ml-1.5 font-sans text-muted-foreground">{}</span>"#, esc(n)))
            .unwrap_or_default();
        return Raw(format!(r#"<span class="font-mono text-xs">{}{name}</span>"#, esc(v)));
    }
    let t = truthy(Some(&Value::String(v.into())));
    if k == "running" || k == "active" {
        return Raw(format!(
            r#"<span class="flex items-center gap-1.5">{}{}</span>"#,
            c::dot(if t { "ok" } else { "idle" }),
            if t { "예" } else { "아니오" }
        ));
    }
    if k == "dynamic" {
        return Raw(if t {
            c::badge("idle", "자동").0
        } else {
            r#"<span class="text-muted-foreground">직접</span>"#.into()
        });
    }
    if k.ends_with("bytes") || k == "rx" || k == "tx" || k == "size" {
        return Raw(format!(
            r#"<span class="tabular-nums">{}</span>"#,
            esc(&fmt::bytes(v.parse().unwrap_or(0.0)))
        ));
    }
    if k == "last-handshake" {
        return Raw(esc(&fmt::ago(v)));
    }
    if k == "comment" || k == "name" {
        return Raw(format!(r#"<span class="font-medium">{}</span>"#, esc(v)));
    }
    if schema::is_plain_text(k) {
        return Raw(esc(&schema::short_value(k, v)));
    }
    Raw(format!(
        r#"<span class="font-mono text-xs">{}</span>"#,
        esc(&schema::display_value(k, v))
    ))
}

/// 기록 값들(문자열).
fn strs(r: &Row) -> Vec<(String, String)> {
    r.iter().map(|(k, v)| (k.clone(), sval(v))).collect()
}

fn sample_keys(rows: &[Row]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for k in r.keys() {
            if !out.contains(k) {
                out.push(k.clone());
            }
        }
    }
    out
}

fn record_sheet(path: &str, menu: &Menu, record: Option<&Row>, sample: &[String], fc: &FieldCtx, q: &str) -> Sheet {
    let is_new = record.is_none();
    let dynamic = record.is_some_and(|r| r.truthy("dynamic"));
    let ro = dynamic || menu.readonly;
    let close_href = href(path, &[("q", q)]);
    let mut rows = Vec::new();
    let mut ro_rows = Vec::new();
    let mut status = Vec::new();
    let mut present: Vec<String> = Vec::new();
    match record {
        Some(r) => {
            for (k, v) in strs(r) {
                if ro {
                    ro_rows.push(FieldRowT::readonly(&k, &v));
                } else if schema::is_readonly(&k) {
                    status.push(StatusRow::new(&k, &v));
                } else {
                    rows.push(FieldRowT::new(&k, Some(&v), &v, fc, false));
                    present.push(k);
                }
            }
        }
        None => {
            let keys: Vec<String> = match menu.add_fields {
                Some(a) => a.iter().map(|s| s.to_string()).collect(),
                None => sample.iter().filter(|k| !schema::is_readonly(k)).take(8).cloned().collect(),
            };
            for k in keys {
                let removable = !menu.add_fields.is_some_and(|a| a.contains(&k.as_str()));
                rows.push(FieldRowT::new(&k, Some(""), "", fc, removable));
                present.push(k);
            }
        }
    }
    let name = record.map(name_of).unwrap_or_default();
    Sheet {
        title: if is_new { format!("{} 추가", menu.title) } else { name.clone() },
        dynamic,
        disabled: record.is_some_and(|r| r.truthy("disabled")),
        ro,
        is_new,
        id: record.map(|r| r.id().to_string()).unwrap_or_default(),
        reset_href: match record {
            Some(r) => href(path, &[("id", r.id()), ("q", q)]),
            None => href(path, &[("add", "1"), ("q", q)]),
        },
        name,
        close_href,
        ro_rows,
        form: Sections::new(rows, status, (!ro).then(|| Picker::new(path, &present, sample, false))),
    }
}

async fn menu_view(ctx: &Ctx, q: &Q) -> MenuView {
    let path = q.path.trim_matches('/').to_string();
    let menu = schema::menu_of(&path);
    let mut v = MenuView {
        icon: menu_icon(&path, menu.group),
        hint: schema::menu_hint(&path).unwrap_or(""),
        self_href: href(&path, &[]),
        path: menu.path.clone(),
        menu: menu.clone(),
        error: None,
        single: None,
        list: None,
        sheet: None,
    };
    let data = match ctx.get(&path).await {
        Ok(d) => d,
        Err(e) => {
            v.error = Some(e.0);
            return v;
        }
    };
    match data {
        Value::Object(obj) => {
            let fc = field_ctx(ctx).await;
            let mut rows = Vec::new();
            let mut status = Vec::new();
            for (k, val) in strs(&obj) {
                if schema::is_readonly(&k) {
                    status.push(StatusRow::new(&k, &val));
                } else {
                    rows.push(FieldRowT::new(&k, Some(&val), &val, &fc, false));
                }
            }
            v.single = Some(Sections::new(rows, status, None));
        }
        data => {
            let rows = crate::model::rows(data);
            let (names, fc) = tokio::join!(ip_names(ctx), async {
                if q.id.is_empty() && q.add.is_empty() {
                    FieldCtx::default()
                } else {
                    field_ctx(ctx).await
                }
            });
            let sample = sample_keys(&rows);
            let cols: Vec<String> = if menu.columns.is_empty() {
                sample
                    .iter()
                    .filter(|k| !schema::is_readonly(k) && *k != "disabled")
                    .take(6)
                    .cloned()
                    .collect()
            } else {
                menu.columns.iter().map(|s| s.to_string()).collect()
            };
            let has_toggle = !menu.readonly && rows.iter().any(|r| r.contains_key("disabled"));
            let ql = q.q.to_lowercase();
            let name_for = |r: &Row, k: &str| names.get(r.s(k).split(':').next().unwrap_or("")).cloned().unwrap_or_default();
            let matched: Vec<&Row> = rows
                .iter()
                .filter(|r| {
                    ql.is_empty() || {
                        let all: Vec<String> = r.values().map(sval).collect();
                        format!("{} {} {}", all.join(" "), name_for(r, "src-address"), name_for(r, "dst-address"))
                            .to_lowercase()
                            .contains(&ql)
                    }
                })
                .collect();
            let visible: Vec<&Row> = matched.iter().take(menu.limit.unwrap_or(5000)).copied().collect();
            let count = if matched.len() > visible.len() {
                format!("{}개 표시 / {}개", visible.len(), matched.len())
            } else {
                format!("{}개", visible.len())
            };
            let list_rows = visible
                .iter()
                .map(|r| {
                    let id = r.id();
                    let label = format!("{} · {}", menu.title, name_of(r));
                    ListRow {
                        href: if id.is_empty() {
                            String::new()
                        } else {
                            href(&path, &[("id", id), ("q", &q.q)])
                        },
                        disabled: r.truthy("disabled"),
                        cells: cols
                            .iter()
                            .map(|c| {
                                let val = r.get(c).map(sval).unwrap_or_default();
                                Cell {
                                    html: cell(c, &val, &names),
                                    title: val,
                                }
                            })
                            .collect(),
                        toggle: (!r.truthy("dynamic")).then(|| {
                            c::toggle(
                                !r.truthy("disabled"),
                                &format!("/raw/toggle?path={}&id={}&name={}", urlenc(&path), urlenc(id), urlenc(&label)),
                                r#"aria-label="사용""#,
                            )
                        }),
                    }
                })
                .collect();
            if !menu.readonly && q.add == "1" {
                v.sheet = Some(record_sheet(&path, &menu, None, &sample, &fc, &q.q));
            } else if !q.id.is_empty()
                && let Some(r) = rows.iter().find(|r| r.id() == q.id)
            {
                v.sheet = Some(record_sheet(&path, &menu, Some(r), &sample, &fc, &q.q));
            }
            v.list = Some(ListV {
                q: q.q.clone(),
                count,
                cols: cols.iter().map(|c| schema::label(c).into_owned()).collect(),
                empty: if rows.is_empty() { "항목 없음" } else { "검색 결과 없음" },
                rows: list_rows,
                has_toggle,
                can_add: !menu.readonly,
                add_href: href(&path, &[("add", "1"), ("q", &q.q)]),
            });
        }
    }
    v
}

async fn page(ctx: Ctx, Query(q): Query<Q>) -> Page {
    let (catalog, view) = if q.path.is_empty() {
        (Some(catalog(&q.q)), None)
    } else {
        (None, Some(menu_view(&ctx, &q).await))
    };
    Ok(render(View {
        shell: ctx.shell("/raw").await,
        catalog,
        view,
    }))
}

// ---------- 쓰기 ----------

/// 폼 값: 키 → 값들(같은 이름이 여러 번 올 수 있다: flags 체크 상자, 필드 목록 k).
struct FormVals(Vec<(String, String)>);

impl FormVals {
    fn one(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
    }
    fn get(&self, k: &str) -> String {
        self.one(k).unwrap_or("").to_string()
    }
    fn all(&self, k: &str) -> Vec<&str> {
        self.0.iter().filter(|(x, _)| x == k).map(|(_, v)| v.as_str()).collect()
    }
    /// 편집 중인 필드(화면 순서).
    fn keys(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for k in self.all("k") {
            if !out.iter().any(|x| x == k) {
                out.push(k.to_string());
            }
        }
        out
    }
    /// 필드 하나의 새 값. 원래 상태와 같으면 원래 값 그대로(표기 차이로 바뀐 것처럼 보이지 않게).
    fn value(&self, key: &str) -> (Option<String>, String) {
        let orig = self.one(&format!("o:{key}")).map(str::to_string);
        let vk = format!("v:{key}");
        let o = orig.as_deref();
        let on_of = |v: &str| v == "true" || v == "yes";
        let val = if key == "disabled" {
            let on = self.one(&vk).is_some();
            if on == !on_of(o.unwrap_or("")) {
                o.unwrap_or("").to_string()
            } else if on {
                "false".into()
            } else {
                "true".into()
            }
        } else {
            match schema::control_kind(key, o, "") {
                Kind::Bool => {
                    let on = self.one(&vk).is_some();
                    if on == on_of(o.unwrap_or("")) {
                        o.unwrap_or("").to_string()
                    } else {
                        let yes = matches!(o, Some("yes" | "no"));
                        match (yes, on) {
                            (true, true) => "yes",
                            (true, false) => "no",
                            (false, true) => "true",
                            (false, false) => "false",
                        }
                        .into()
                    }
                }
                Kind::Flags if schema::field(key).is_some_and(|d| !d.options.is_empty()) => {
                    let opts = schema::field(key).map(|d| d.options).unwrap_or(&[]);
                    let picked = self.all(&vk);
                    let before: Vec<&str> = o
                        .unwrap_or("")
                        .trim_start_matches('!')
                        .split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .collect();
                    let same = opts.iter().all(|(v, _, _)| picked.contains(v) == before.contains(v));
                    if same && o.is_some() {
                        o.unwrap_or("").to_string()
                    } else {
                        opts.iter()
                            .filter(|(v, _, _)| picked.contains(v))
                            .map(|(v, _, _)| *v)
                            .collect::<Vec<_>>()
                            .join(",")
                    }
                }
                _ => self.get(&vk),
            }
        };
        (orig, val)
    }
}

/// 저장 후 편집 창을 닫고 메뉴 목록으로 돌아간다(알림·되돌리기 포함).
fn saved_to(label: &str, change: Option<String>, to: &str) -> Response {
    let mut r = ui::trigger(json!({ "toast": { "kind": "ok", "msg": format!("{label} 완료"), "undo": change }, "closeModal": true }));
    let loc = json!({ "path": to, "target": "#content", "select": "#content", "swap": "outerHTML" }).to_string();
    if let Ok(v) = HeaderValue::from_str(&loc) {
        r.headers_mut().insert("hx-location", v);
    }
    r
}

async fn save(ctx: Ctx, Form(pairs): Form<Vec<(String, String)>>) -> Response {
    let f = FormVals(pairs);
    let path = f.get("path");
    let mode = f.get("mode");
    let menu = schema::menu_of(&path);
    let back = href(&path, &[("q", &f.get("q"))]);
    let mut body = Map::new();
    for k in f.keys() {
        if schema::is_readonly(&k) {
            continue;
        }
        let (orig, val) = f.value(&k);
        let send = if mode == "new" {
            !val.is_empty()
        } else {
            val != orig.unwrap_or_default()
        };
        if send {
            body.insert(k, Value::String(val));
        }
    }
    match mode.as_str() {
        "new" => {
            let label = format!("{} 추가", menu.title);
            match ctx.change(Method::PUT, &path, Some(Value::Object(body)), &label).await {
                Ok(id) => saved_to(&label, id, &back),
                Err(e) => ui::failed(&label, e),
            }
        }
        "single" => {
            let label = format!("{} 변경", menu.title);
            if body.is_empty() {
                return ui::toast("ok", "바뀐 내용 없음", None);
            }
            ui::done(
                &label,
                ctx.change(Method::POST, &format!("{path}/set"), Some(Value::Object(body)), &label)
                    .await,
            )
        }
        _ => {
            let label = format!("{} · {} 변경", menu.title, f.get("name"));
            if body.is_empty() {
                return saved_to("변경 없음", None, &back);
            }
            match ctx
                .change(Method::PATCH, &format!("{path}/{}", f.get("id")), Some(Value::Object(body)), &label)
                .await
            {
                Ok(id) => saved_to(&label, id, &back),
                Err(e) => ui::failed(&label, e),
            }
        }
    }
}

async fn delete(ctx: Ctx, Form(pairs): Form<Vec<(String, String)>>) -> Response {
    let f = FormVals(pairs);
    let path = f.get("path");
    let menu = schema::menu_of(&path);
    let label = format!("{} · {} 삭제", menu.title, f.get("name"));
    match ctx.change(Method::DELETE, &format!("{path}/{}", f.get("id")), None, &label).await {
        Ok(id) => saved_to(&label, id, &href(&path, &[("q", &f.get("q"))])),
        Err(e) => ui::failed(&label, e),
    }
}

#[derive(Deserialize)]
struct ToggleQ {
    path: String,
    id: String,
    name: String,
}

async fn toggle(ctx: Ctx, Query(t): Query<ToggleQ>, Form(form): Form<HashMap<String, String>>) -> Response {
    let on = ui::form::flag(&form, "on");
    let label = format!("{} {}", t.name, if on { "켜기" } else { "끄기" });
    let body = json!({ "disabled": if on { "false" } else { "true" } });
    ui::done(
        &label,
        ctx.change(Method::PATCH, &format!("{}/{}", t.path, t.id), Some(body), &label).await,
    )
}

/// 편집 창에 필드를 끼워 넣거나(add) 뺀다(remove). 선택 상자는 남은 후보로 다시 그린다.
async fn field(ctx: Ctx, Form(pairs): Form<Vec<(String, String)>>) -> Response {
    let f = FormVals(pairs);
    let path = f.get("path");
    let add = f.get("add");
    let remove = f.get("remove");
    let mut present = f.keys();
    present.retain(|k| *k != remove);
    let sample = sample_keys(&ctx.list(&path).await.unwrap_or_default());
    if add.is_empty() || schema::is_readonly(&add) || present.contains(&add) {
        return Picker::new(&path, &present, &sample, true).html().0.into_response();
    }
    present.push(add.clone());
    let fc = field_ctx(&ctx).await;
    let row = FieldRowT::new(&add, None, "", &fc, true);
    let html = format!("{}{}", row.html(), Picker::new(&path, &present, &sample, true).html());
    let mut r = ([("content-type", "text/html; charset=utf-8")], html).into_response();
    let target = format!("#fields-{}", schema::section_of(&add).key());
    if let Ok(v) = HeaderValue::from_str(&target) {
        r.headers_mut().insert("hx-retarget", v);
    }
    r.headers_mut().insert("hx-reswap", HeaderValue::from_static("beforeend"));
    r
}
