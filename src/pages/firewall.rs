//! 방화벽: 허용·차단(filter), 주소 변환(nat), 표시 규칙(mangle), 주소 목록(address-list).
//! 규칙은 체인별로 묶어 위에서부터 보여 주고, 켜고 끄기·순서 바꾸기·편집(고급 설정)·주소 목록 추가·삭제를 한다.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use askama::Template;
use axum::{
    Form, Router,
    extract::Query,
    http::Method,
    response::Response,
    routing::{get, post},
};
use serde_json::{Value, json};

use crate::{
    AppState,
    model::{Row, RowExt, Tone, rules},
    ui::{
        self, Ctx, Page, Raw, Shell, c, fmt,
        form::{Field, FormDialog, val},
        render, urlenc,
    },
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/firewall", get(page))
        .route("/firewall/toggle", post(toggle))
        .route("/firewall/move", post(move_rule))
        .route("/firewall/dialog/addr", get(addr_dialog))
        .route("/firewall/addr", post(add_addr))
        .route("/firewall/addr/delete", post(remove_addr))
}

const CHAIN_TITLE: &[(&str, &str)] = &[
    ("input", "라우터로 들어오는 접속"),
    ("forward", "라우터를 거쳐 가는 접속"),
    ("output", "라우터가 내보내는 접속"),
    ("srcnat", "나가는 주소 변환"),
    ("dstnat", "들어오는 주소 변환"),
    ("prerouting", "들어온 직후"),
    ("postrouting", "나가기 직전"),
];
const ORDER: &[&str] = &["input", "forward", "output", "srcnat", "dstnat", "prerouting"];

/// 탭 이름 → 라우터 경로. 폼 값으로 경로를 받지 않고 이 표에서만 고른다.
fn table_of(tab: &str) -> Option<&'static str> {
    Some(match tab {
        "filter" => "ip/firewall/filter",
        "nat" => "ip/firewall/nat",
        "mangle" => "ip/firewall/mangle",
        _ => return None,
    })
}

/// RouterOS 내부 id("*1A")만 받는다(경로에 그대로 붙이므로).
fn valid_id(id: &str) -> bool {
    id.len() > 1 && id.starts_with('*') && id[1..].chars().all(|c| c.is_ascii_alphanumeric())
}

fn name_of(r: &Row) -> String {
    if r.s("comment").is_empty() {
        "규칙".into()
    } else {
        r.s("comment").to_string()
    }
}

/// 규칙 한 줄.
struct RuleView {
    n: usize,
    icon: &'static str,
    tile_tone: &'static str,
    verb: String,
    verb_cls: &'static str,
    target: String,
    cond: String,
    /// "defconf:" 로 시작하면 뒷부분(기본 규칙 표시).
    defconf: Option<String>,
    comment: String,
    dynamic: bool,
    disabled: bool,
    bytes: String,
    packets: String,
    title: String,
    bar: Raw,
    up: Option<String>,
    down: Option<String>,
    edit: String,
    toggle: Raw,
}

struct Chain {
    code: String,
    title: String,
    rules: Vec<RuleView>,
}

struct Addr {
    address: String,
    comment: String,
    disabled: bool,
    dynamic: bool,
    vals: String,
    /// 관리자 원격 접속 허용 목록이면 지우기 전에 확인.
    guarded: bool,
}

#[derive(Template)]
#[template(path = "pages/firewall.html")]
struct View {
    shell: Shell,
    tab: String,
    counts: [usize; 4],
    raw_href: String,
    chains: Vec<Chain>,
    lists: Vec<(String, Vec<Addr>)>,
}

#[derive(serde::Deserialize, Default)]
struct Params {
    tab: Option<String>,
}

fn chain_order(c: &str) -> usize {
    ORDER.iter().position(|o| *o == c).unwrap_or(99)
}

/// 원본 RuleList 와 같은 계산. rules 는 한 체인, all 은 표 전체(라우터 순서).
fn rule_views(tab: &str, table: &str, rules: &[&Row]) -> Vec<RuleView> {
    let editable: Vec<&str> = rules.iter().filter(|r| !r.truthy("dynamic")).map(|r| r.id()).collect();
    let max = rules.iter().map(|r| r.num("bytes")).fold(0.0, f64::max);
    rules
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (verb, tone) = rules::action(r.s("action"));
            let ei = editable.iter().position(|x| *x == r.id());
            let on = !r.truthy("disabled");
            let comment = r.s("comment");
            let mv = |dir: &str| json!({ "t": tab, "id": r.id(), "dir": dir }).to_string();
            // 라우터로 들어오는 접속을 허용하던 규칙을 끄면 이 화면에 못 들어올 수 있다.
            let lockout = on && r.s("chain") == "input" && r.s("action") == "accept";
            let extra = if lockout {
                format!(
                    r#"hx-confirm="{}" data-confirm-message="라우터로 들어오는 접속을 허용하던 규칙입니다. 끄면 이 화면에서 라우터에 접속하지 못할 수 있습니다." data-confirm-ok="끄기" data-danger data-revert"#,
                    ui::esc(&format!("{} 끄기", name_of(r)))
                )
            } else {
                String::new()
            };
            let cond = rules::conditions(r);
            let bytes = fmt::bytes(r.num("bytes"));
            RuleView {
                n: i + 1,
                icon: rules::action_icon(r.s("action")),
                tile_tone: match tone {
                    Tone::Ok => "ok",
                    Tone::Bad => "bad",
                    _ => "brand",
                },
                verb_cls: match tone {
                    Tone::Ok => "text-ok",
                    Tone::Bad => "text-bad",
                    Tone::Warn => "",
                    Tone::Idle => "text-primary",
                },
                verb,
                target: rules::target(r),
                cond: if cond.is_empty() {
                    "모든 접속".into()
                } else {
                    cond.join(", ")
                },
                defconf: comment.strip_prefix("defconf:").map(|s| s.trim().to_string()),
                comment: comment.to_string(),
                dynamic: r.truthy("dynamic"),
                disabled: !on,
                title: format!("{bytes} · {} 패킷", fmt::thousands(r.num("packets"))),
                bytes,
                packets: fmt::compact(r.num("packets")),
                bar: c::bar(
                    r.num("bytes"),
                    max,
                    true,
                    if tone == Tone::Bad { "var(--bad)" } else { "var(--chart-1)" },
                    "",
                ),
                up: ei.filter(|&e| e > 0).map(|_| mv("up")),
                down: ei.filter(|&e| e + 1 < editable.len()).map(|_| mv("down")),
                edit: format!("/raw?path={table}&id={}", urlenc(r.id())),
                toggle: c::toggle(on, &format!("/firewall/toggle?t={tab}&id={}", urlenc(r.id())), &extra),
            }
        })
        .collect()
}

async fn page(ctx: Ctx, Query(p): Query<Params>) -> Page {
    let tab = match p.tab.as_deref() {
        Some(t @ ("nat" | "mangle" | "lists")) => t.to_string(),
        _ => "filter".to_string(),
    };
    let (filter, nat, mangle, alist) = tokio::try_join!(
        ctx.list("ip/firewall/filter"),
        ctx.list("ip/firewall/nat"),
        ctx.list("ip/firewall/mangle"),
        ctx.list("ip/firewall/address-list"),
    )?;
    let counts = [filter.len(), nat.len(), mangle.len(), alist.len()];

    let mut chains = Vec::new();
    if let Some(table) = table_of(&tab) {
        let rows = match tab.as_str() {
            "nat" => &nat,
            "mangle" => &mangle,
            _ => &filter,
        };
        let mut names: Vec<&str> = Vec::new();
        for r in rows {
            if !names.contains(&r.s("chain")) {
                names.push(r.s("chain"));
            }
        }
        names.sort_by_key(|c| chain_order(c));
        for name in names {
            let in_chain: Vec<&Row> = rows.iter().filter(|r| r.s("chain") == name).collect();
            chains.push(Chain {
                code: name.to_string(),
                title: CHAIN_TITLE
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_else(|| name.to_string()),
                rules: rule_views(&tab, table, &in_chain),
            });
        }
    }

    // 목록 이름은 라우터가 준 순서대로.
    let mut lists: Vec<(String, Vec<Addr>)> = Vec::new();
    for a in &alist {
        let item = Addr {
            address: a.s("address").to_string(),
            comment: a.s("comment").to_string(),
            disabled: a.truthy("disabled"),
            dynamic: a.truthy("dynamic"),
            vals: json!({ "id": a.id(), "list": a.s("list"), "address": a.s("address") }).to_string(),
            guarded: a.s("list") == "admin-allowed",
        };
        match lists.iter_mut().find(|(n, _)| n == a.s("list")) {
            Some((_, v)) => v.push(item),
            None => lists.push((a.s("list").to_string(), vec![item])),
        }
    }

    let raw_path = table_of(&tab).unwrap_or("ip/firewall/address-list");
    Ok(render(View {
        shell: ctx.shell("/firewall").await,
        raw_href: format!("/raw?path={raw_path}"),
        tab,
        counts,
        chains,
        lists,
    }))
}

#[derive(serde::Deserialize)]
struct Target {
    t: String,
    id: String,
}

async fn toggle(ctx: Ctx, Query(q): Query<Target>, Form(form): Form<HashMap<String, String>>) -> Response {
    let Some(table) = table_of(&q.t) else {
        return ui::toast("bad", "알 수 없는 규칙 표", None);
    };
    if !valid_id(&q.id) {
        return ui::toast("bad", "잘못된 규칙", None);
    }
    let on = ui::form::flag(&form, "on");
    let path = format!("{table}/{}", q.id);
    let name = match ctx.one(&path).await {
        Ok(r) => name_of(&r),
        Err(e) => return ui::failed(if on { "규칙 켜기" } else { "규칙 끄기" }, e),
    };
    let label = format!("{name} {}", if on { "켜기" } else { "끄기" });
    let r = ctx
        .change(
            Method::PATCH,
            &path,
            Some(json!({ "disabled": if on { "false" } else { "true" } })),
            &label,
        )
        .await;
    ui::done(&label, r)
}

/// 원본과 같은 move: 위로는 바로 위 편집 가능한 규칙 앞으로,
/// 아래로는 바로 아래 편집 가능한 규칙의 (표 전체에서) 다음 규칙 앞으로, 다음이 없으면 맨 끝으로.
fn move_body(chain: &[&Row], all: &[Row], id: &str, up: bool) -> Option<Value> {
    let editable: Vec<&str> = chain.iter().filter(|r| !r.truthy("dynamic")).map(|r| r.id()).collect();
    let i = editable.iter().position(|x| *x == id)?;
    if up {
        let dest = editable.get(i.checked_sub(1)?)?;
        return Some(json!({ "numbers": id, "destination": dest }));
    }
    let after = editable.get(i + 1)?;
    let fi = all.iter().position(|x| x.id() == *after)?;
    Some(match all.get(fi + 1) {
        Some(dest) => json!({ "numbers": id, "destination": dest.id() }),
        None => json!({ "numbers": id }),
    })
}

async fn move_rule(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let (tab, id, up) = (val(&form, "t"), val(&form, "id"), val(&form, "dir") == "up");
    let Some(table) = table_of(&tab) else {
        return ui::toast("bad", "알 수 없는 규칙 표", None);
    };
    let fallback = if up { "규칙 위로" } else { "규칙 아래로" };
    let all = match ctx.list(table).await {
        Ok(v) => v,
        Err(e) => return ui::failed(fallback, e),
    };
    let Some(r) = all.iter().find(|r| r.id() == id) else {
        return ui::toast(
            "bad",
            &format!("{fallback} 실패"),
            Some("규칙을 찾을 수 없습니다. 다른 곳에서 바뀌었을 수 있습니다."),
        );
    };
    let label = format!("{} {}", name_of(r), if up { "위로" } else { "아래로" });
    let chain: Vec<&Row> = all.iter().filter(|x| x.s("chain") == r.s("chain")).collect();
    let Some(body) = move_body(&chain, &all, &id, up) else {
        return ui::toast("bad", &format!("{label} 실패"), Some("더 옮길 수 없습니다."));
    };
    // 순서 바꾸기는 되돌리기(반대 요청)를 만들 수 없어 알림에 되돌리기 버튼을 붙이지 않는다.
    match ctx.change(Method::POST, &format!("{table}/move"), Some(body), &label).await {
        Ok(_) => ui::changed(&label, None),
        Err(e) => ui::failed(&label, e),
    }
}

async fn addr_dialog(ctx: Ctx) -> Page {
    let alist = ctx.list("ip/firewall/address-list").await?;
    let mut names: Vec<String> = Vec::new();
    for a in &alist {
        if !names.iter().any(|n| n == a.s("list")) {
            names.push(a.s("list").to_string());
        }
    }
    Ok(FormDialog::new("주소 추가", "/firewall/addr")
        .field(
            Field::text("list", "목록", names.first().map(String::as_str).unwrap_or(""))
                .required()
                .suggest(names.iter().map(|n| (n.clone(), String::new(), Vec::new())).collect()),
        )
        .field(
            Field::text("address", "주소", "")
                .placeholder("1.2.3.4 또는 1.2.3.0/24")
                .mono()
                .required(),
        )
        .field(Field::text("comment", "메모", ""))
        .into_response())
}

async fn add_addr(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let (list, address, comment) = (val(&form, "list"), val(&form, "address"), val(&form, "comment"));
    let label = format!("{list}에 {address} 추가");
    if list.is_empty() || address.is_empty() {
        return ui::toast("bad", &format!("{label} 실패"), Some("목록과 주소를 입력하세요."));
    }
    let mut body = BTreeMap::new();
    body.insert("list", list.as_str());
    body.insert("address", address.as_str());
    if !comment.is_empty() {
        body.insert("comment", comment.as_str());
    }
    let r = ctx.change(Method::PUT, "ip/firewall/address-list", Some(json!(body)), &label).await;
    ui::done(&label, r)
}

async fn remove_addr(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let (id, list, address) = (val(&form, "id"), val(&form, "list"), val(&form, "address"));
    let label = format!("{list}에서 {address} 삭제");
    if !valid_id(&id) {
        return ui::toast("bad", &format!("{label} 실패"), Some("잘못된 항목"));
    }
    let r = ctx
        .change(Method::DELETE, &format!("ip/firewall/address-list/{id}"), None, &label)
        .await;
    ui::done(&label, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, chain: &str, dynamic: bool) -> Row {
        json!({ ".id": id, "chain": chain, "dynamic": if dynamic { "true" } else { "false" } })
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn moves_like_original() {
        let all = vec![
            row("*D", "forward", true),
            row("*1", "input", false),
            row("*2", "input", false),
            row("*3", "forward", false),
            row("*4", "input", false),
        ];
        let chain: Vec<&Row> = all.iter().filter(|r| r.s("chain") == "input").collect();
        assert_eq!(
            move_body(&chain, &all, "*2", true),
            Some(json!({ "numbers": "*2", "destination": "*1" }))
        );
        // *1 아래로: 다음 편집 가능 규칙 *2 의 표 전체 다음(*3) 앞으로.
        assert_eq!(
            move_body(&chain, &all, "*1", false),
            Some(json!({ "numbers": "*1", "destination": "*3" }))
        );
        // *2 아래로: 다음은 *4, 그 뒤가 없어 맨 끝으로.
        assert_eq!(move_body(&chain, &all, "*2", false), Some(json!({ "numbers": "*2" })));
        assert_eq!(move_body(&chain, &all, "*1", true), None);
        assert_eq!(move_body(&chain, &all, "*4", false), None);
    }
}
