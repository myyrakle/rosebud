//! 변경 기록. rosebud 로 바꾼 모든 설정을 이전 값과 함께 보여 주고 되돌린다.

use std::{collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    response::Response,
    routing::{get, post},
};
use serde_json::Value;

use crate::{
    AppState,
    journal::Entry,
    ui::{self, Ctx, Page, Shell, UiError, render},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/changes", get(page)).route("/changes/undo", post(undo))
}

fn verb(m: &str) -> &'static str {
    match m {
        "PATCH" => "수정",
        "PUT" => "추가",
        "DELETE" => "삭제",
        _ => "실행",
    }
}

fn show(k: &str, v: Option<&Value>) -> String {
    if k == "password" || k == "private-key" {
        return "••••".into();
    }
    match v {
        None | Some(Value::Null) => "∅".into(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// 표 한 줄.
struct Item {
    id: String,
    ts: String,
    title: String,
    ok: bool,
    undone: bool,
    error: String,
    target: String,
    /// (필드, 이전, 이후). 수정이 아닐 때는 summary 를 쓴다.
    diff: Vec<(String, String, String)>,
    summary: String,
    undoable: bool,
}

impl Item {
    fn from(c: &Entry) -> Self {
        let is_set = c.method == "PATCH" || (c.method == "POST" && c.path.ends_with("/set"));
        let undoable = c.ok
            && !c.undone
            && ((is_set && !c.before.is_null())
                || (c.method == "PUT" && c.after.get(".id").is_some())
                || (c.method == "DELETE" && !c.before.is_null()));
        let body = c.body.as_object();
        let mut diff = Vec::new();
        let mut summary = String::new();
        if let Some(body) = body.filter(|_| (c.method == "PATCH" || c.method == "POST") && !c.before.is_null()) {
            for (k, v) in body {
                if k != ".id" {
                    diff.push((k.clone(), show(k, c.before.get(k)), show(k, Some(v))));
                }
            }
        } else if c.method == "DELETE" && !c.before.is_null() {
            summary = ["comment", "name", "address"]
                .iter()
                .find_map(|k| c.before.get(*k).and_then(Value::as_str))
                .unwrap_or("")
                .to_string();
        } else if let Some(b) = body {
            summary = b
                .iter()
                .map(|(k, v)| format!("{k}={}", show(k, Some(v))))
                .collect::<Vec<_>>()
                .join(" ");
        }
        let error = ["detail", "message"]
            .iter()
            .find_map(|k| c.error.get(*k).and_then(Value::as_str))
            .unwrap_or("")
            .to_string();
        Item {
            id: c.id.clone(),
            ts: c.ts.clone(),
            title: c.label.clone().unwrap_or_else(|| verb(&c.method).into()),
            ok: c.ok,
            undone: c.undone,
            error,
            target: format!("{} {}", verb(&c.method), c.path),
            diff,
            summary,
            undoable,
        }
    }
}

#[derive(Template)]
#[template(path = "pages/changes.html")]
struct View {
    shell: Shell,
    items: Vec<Item>,
}

async fn page(ctx: Ctx) -> Page {
    let mut entries = ctx
        .state
        .journal
        .read()
        .await
        .map_err(|e| UiError(format!("변경 기록을 읽을 수 없음: {e}")))?;
    entries.reverse();
    Ok(render(View {
        shell: ctx.shell("/changes").await,
        items: entries.iter().map(Item::from).collect(),
    }))
}

async fn undo(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let id = ui::form::val(&form, "id");
    match ctx.undo(&id).await {
        Ok(cid) => ui::trigger(serde_json::json!({ "toast": { "kind": "ok", "msg": "되돌렸습니다", "undo": cid }, "changed": true })),
        Err(e) => ui::failed("되돌리기", e),
    }
}
