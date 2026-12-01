//! 포트포워딩: dstnat 규칙 목록, 추가·수정·삭제·켜고 끄기.

use std::{collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::Path,
    http::Method,
    response::Response,
    routing::{get, post},
};
use serde_json::{Map, Value, json};

use crate::{
    AppState,
    model::{Row, RowExt},
    ui::{
        self, Ctx, Page, Shell, fmt,
        form::{Field, FormDialog, flag, val},
        render,
    },
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ports", get(page))
        .route("/ports/dialog/add", get(add_dialog))
        .route("/ports/add", post(add))
        .route("/ports/dialog/edit/{id}", get(edit_dialog))
        .route("/ports/edit/{id}", post(edit))
        .route("/ports/delete/{id}", post(remove))
        .route("/ports/toggle/{id}", post(toggle))
}

/// 표 한 줄.
struct Rule {
    id: String,
    comment: String,
    outside: String,
    inside: String,
    device: String,
    cond: String,
    bytes: f64,
    bytes_str: String,
    disabled: bool,
    delete_message: String,
}

impl Rule {
    fn toggle_url(&self) -> String {
        format!("/ports/toggle/{}", self.id)
    }
    fn delete_title(&self) -> String {
        format!("{} 삭제", if self.comment.is_empty() { "규칙" } else { &self.comment })
    }
}

#[derive(Template)]
#[template(path = "pages/ports.html")]
struct View {
    shell: Shell,
    rules: Vec<Rule>,
    max: f64,
}

impl View {
    fn count(&self) -> String {
        format!("{}개", self.rules.len())
    }
}

/// 들어오는 회선 후보: ether1 과 macvlan 회선.
fn wan_ifaces(ifaces: &[Row]) -> Vec<String> {
    ifaces
        .iter()
        .filter(|i| i.s("name") == "ether1" || i.s("type") == "macvlan")
        .map(|i| i.s("name").to_string())
        .collect()
}

/// 이 IP 를 받은 기기 이름(DHCP 메모 또는 호스트 이름).
fn dev_name(leases: &[Row], ip: &str) -> String {
    leases
        .iter()
        .find(|l| l.s("address") == ip)
        .map(|l| {
            if l.s("comment").is_empty() {
                l.s("host-name")
            } else {
                l.s("comment")
            }
            .to_string()
        })
        .unwrap_or_default()
}

/// 규칙 조건을 사람이 읽는 문장으로.
fn conditions(r: &Row) -> String {
    let mut c = Vec::new();
    if !r.s("in-interface").is_empty() {
        c.push(format!("{} 회선으로 들어올 때", r.s("in-interface")));
    }
    if !r.s("in-interface-list").is_empty() {
        c.push(format!("{} 쪽에서 들어올 때", r.s("in-interface-list")));
    }
    let src = r.s("src-address");
    if !src.is_empty() {
        c.push(if src.starts_with("192.168.") {
            "사무실 안에서".to_string()
        } else {
            format!("{src}에서")
        });
    }
    if !r.s("dst-address").is_empty() {
        c.push(format!("{}(으)로 올 때", r.s("dst-address")));
    }
    if r.s("dst-address-type") == "local" {
        c.push("라우터 공인 IP로 올 때".into());
    }
    if c.is_empty() { "모든 곳".into() } else { c.join(", ") }
}

fn rule_label(r: &Row) -> &str {
    if r.s("comment").is_empty() {
        "포트포워딩"
    } else {
        r.s("comment")
    }
}

async fn page(ctx: Ctx) -> Page {
    let (nat, leases) = tokio::try_join!(ctx.list("ip/firewall/nat"), ctx.list("ip/dhcp-server/lease"))?;
    let rules: Vec<Rule> = nat
        .iter()
        .filter(|r| r.s("chain") == "dstnat")
        .map(|r| {
            let to = r.s("to-addresses");
            Rule {
                id: r.id().to_string(),
                comment: r.s("comment").to_string(),
                outside: format!(
                    "{} {}",
                    if r.s("protocol").is_empty() { "all" } else { r.s("protocol") }.to_uppercase(),
                    if r.s("dst-port").is_empty() { "전체" } else { r.s("dst-port") }
                ),
                inside: if r.s("to-ports").is_empty() {
                    to.to_string()
                } else {
                    format!("{to}:{}", r.s("to-ports"))
                },
                device: dev_name(&leases, to),
                cond: conditions(r),
                bytes: r.num("bytes"),
                bytes_str: fmt::bytes(r.num("bytes")),
                disabled: r.truthy("disabled"),
                delete_message: format!("{} → {} 전달을 지웁니다.", r.s("dst-port"), to),
            }
        })
        .collect();
    let max = rules.iter().map(|r| r.bytes).fold(0.0, f64::max);
    Ok(render(View {
        shell: ctx.shell("/ports").await,
        rules,
        max,
    }))
}

// ---------- 입력 창 ----------

async fn rule_form(ctx: &Ctx, r: Option<&Row>) -> Page {
    let (ifaces, leases) = tokio::try_join!(ctx.list("interface"), ctx.list("ip/dhcp-server/lease"))?;
    let s = |k: &str| r.map(|r| r.s(k)).unwrap_or("");
    let (title, action, ok) = match r {
        Some(r) => (
            format!("{} 수정", if r.s("comment").is_empty() { "규칙" } else { r.s("comment") }),
            format!("/ports/edit/{}", r.id()),
            "저장",
        ),
        None => ("포트포워딩 추가".to_string(), "/ports/add".to_string(), "추가"),
    };
    let protocol = if s("protocol").is_empty() { "tcp" } else { s("protocol") };
    let iface = match r {
        Some(r) if !r.s("in-interface").is_empty() => r.s("in-interface"),
        Some(_) => "*",
        None => "ether1",
    };
    let suggestions = leases
        .iter()
        .map(|l| {
            let label = if l.s("comment").is_empty() {
                l.s("host-name")
            } else {
                l.s("comment")
            };
            (l.s("address").to_string(), label.to_string(), Vec::new())
        })
        .collect();
    let mut iface_opts = vec![("*".to_string(), "모든 회선".to_string())];
    iface_opts.extend(wan_ifaces(&ifaces).into_iter().map(|n| (n.clone(), n)));
    Ok(FormDialog::new(&title, &action)
        .ok(ok)
        .field(Field::text("comment", "이름", s("comment")))
        .row(vec![
            Field::select(
                "protocol",
                "프로토콜",
                protocol,
                vec![("tcp".into(), "TCP".into()), ("udp".into(), "UDP".into())],
            ),
            Field::text("port", "외부 포트", s("dst-port"))
                .placeholder("8080")
                .mono()
                .required(),
        ])
        .row(vec![
            Field::text("to", "받을 내부 기기 IP", s("to-addresses"))
                .placeholder("192.168.88.x")
                .mono()
                .required()
                .suggest(suggestions),
            Field::text("toPort", "내부 포트", s("to-ports"))
                .placeholder("외부 포트와 같음")
                .mono(),
        ])
        .field(Field::select("iface", "들어오는 회선", iface, iface_opts))
        .into_response())
}

/// 폼 값을 규칙 필드로. in-interface 는 "모든 회선"이면 "".
fn form_body(form: &HashMap<String, String>) -> Map<String, Value> {
    let port = val(form, "port");
    let to_port = val(form, "toPort");
    let iface = val(form, "iface");
    let mut b = Map::new();
    b.insert("comment".into(), val(form, "comment").into());
    b.insert("protocol".into(), val(form, "protocol").into());
    b.insert("to-addresses".into(), val(form, "to").into());
    b.insert("to-ports".into(), if to_port.is_empty() { port.clone() } else { to_port }.into());
    b.insert("dst-port".into(), port.into());
    b.insert("in-interface".into(), if iface == "*" { String::new() } else { iface }.into());
    b
}

async fn add_dialog(ctx: Ctx) -> Page {
    rule_form(&ctx, None).await
}

async fn edit_dialog(ctx: Ctx, Path(id): Path<String>) -> Page {
    let r = ctx.one(&format!("ip/firewall/nat/{id}")).await?;
    rule_form(&ctx, Some(&r)).await
}

async fn add(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let mut body = form_body(&form);
    if body.get("in-interface").and_then(Value::as_str) == Some("") {
        body.remove("in-interface");
        body.insert("dst-address-type".into(), "local".into());
    }
    let comment = val(&form, "comment");
    let label = format!("{} 포트포워딩 추가", if comment.is_empty() { val(&form, "port") } else { comment });
    let mut full = Map::new();
    full.insert("chain".into(), "dstnat".into());
    full.insert("action".into(), "dst-nat".into());
    full.extend(body);
    let r = ctx.change(Method::PUT, "ip/firewall/nat", Some(Value::Object(full)), &label).await;
    ui::done(&label, r)
}

async fn edit(ctx: Ctx, Path(id): Path<String>, Form(form): Form<HashMap<String, String>>) -> Response {
    let path = format!("ip/firewall/nat/{id}");
    let r = match ctx.one(&path).await {
        Ok(r) => r,
        Err(e) => return ui::failed("포트포워딩 수정", e),
    };
    let label = format!("{} 수정", rule_label(&r));
    let diff: Map<String, Value> = form_body(&form).into_iter().filter(|(k, v)| v.as_str() != Some(r.s(k))).collect();
    if diff.is_empty() {
        return ui::trigger(json!({ "closeModal": true }));
    }
    let res = ctx.change(Method::PATCH, &path, Some(Value::Object(diff)), &label).await;
    ui::done(&label, res)
}

async fn remove(ctx: Ctx, Path(id): Path<String>) -> Response {
    let path = format!("ip/firewall/nat/{id}");
    let label = match ctx.one(&path).await {
        Ok(r) => format!("{} 삭제", rule_label(&r)),
        Err(e) => return ui::failed("포트포워딩 삭제", e),
    };
    let r = ctx.change(Method::DELETE, &path, None, &label).await;
    ui::done(&label, r)
}

async fn toggle(ctx: Ctx, Path(id): Path<String>, Form(form): Form<HashMap<String, String>>) -> Response {
    let on = flag(&form, "on");
    let path = format!("ip/firewall/nat/{id}");
    let label = match ctx.one(&path).await {
        Ok(r) => format!("{} {}", rule_label(&r), if on { "켜기" } else { "끄기" }),
        Err(e) => return ui::failed("포트포워딩 사용 설정", e),
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn row(v: Value) -> Row {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn condition_sentences() {
        assert_eq!(conditions(&row(json!({}))), "모든 곳");
        assert_eq!(
            conditions(&row(
                json!({ "in-interface": "ether1", "src-address": "192.168.88.0/24", "dst-address-type": "local" })
            )),
            "ether1 회선으로 들어올 때, 사무실 안에서, 라우터 공인 IP로 올 때"
        );
        assert_eq!(conditions(&row(json!({ "src-address": "198.51.100.0/24" }))), "198.51.100.0/24에서");
    }

    #[test]
    fn body_fills_inner_port() {
        let f: HashMap<String, String> = [("port", "8080"), ("toPort", ""), ("iface", "*"), ("to", "192.168.88.10")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let b = form_body(&f);
        assert_eq!(b["to-ports"], "8080");
        assert_eq!(b["in-interface"], "");
    }
}
