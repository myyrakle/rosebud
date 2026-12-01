//! 로그인·로그아웃. 입력한 라우터 계정으로 `/rest/system/identity` 를 불러 보고, 맞으면 세션을 만든다.

use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::{ConnectInfo, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Method;
use serde_json::json;

use crate::{
    AppState,
    ui::{COOKIE, esc, is_htmx, render},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/login", get(page).post(login)).route("/logout", post(logout))
}

#[derive(Template)]
#[template(path = "login.html")]
struct View {
    next: String,
    error: String,
    idle_minutes: u64,
}

/// 로그인 뒤 돌아갈 곳. 같은 사이트 경로만 허용한다.
fn safe_next(next: Option<&String>) -> String {
    match next {
        Some(n) if !n.chars().any(char::is_control) && n.starts_with('/') && !n.starts_with("//") && !n.starts_with("/\\") => n.clone(),
        _ => "/".into(),
    }
}

fn session_cookie(state: &AppState, headers: &HeaderMap, value: &str, max_age: u64) -> String {
    let mut c = format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}");
    let https = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https");
    if https || state.cfg.cookie_secure {
        c.push_str("; Secure");
    }
    c
}

fn client_ip(headers: &HeaderMap, addr: SocketAddr) -> String {
    let h = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    h("cf-connecting-ip")
        .map(str::to_string)
        .or_else(|| h("x-forwarded-for").and_then(|v| v.split(',').next()).map(|v| v.trim().to_string()))
        .unwrap_or_else(|| addr.ip().to_string())
}

async fn page(State(state): State<Arc<AppState>>, Query(q): Query<HashMap<String, String>>) -> Response {
    render(View {
        next: safe_next(q.get("next")),
        error: String::new(),
        idle_minutes: state.sessions.idle().as_secs() / 60,
    })
}

fn login_error(msg: &str) -> Response {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        format!(
            r#"<div role="alert" class="rounded-lg bg-bad-soft px-3 py-2 text-sm text-bad">{}</div>"#,
            esc(msg)
        ),
    )
        .into_response()
}

async fn login(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if !is_htmx(&headers) {
        return (StatusCode::FORBIDDEN, "forbidden").into_response();
    }
    let ip = client_ip(&headers, addr);
    if state.sessions.too_many_attempts(&ip) {
        return login_error("로그인 시도가 너무 많습니다. 10분 뒤 다시 시도하세요.");
    }
    let user = form.get("user").map(|s| s.trim().to_string()).unwrap_or_default();
    let pass = form.get("pass").cloned().unwrap_or_default();
    if user.is_empty() || pass.is_empty() {
        return login_error("사용자 이름과 비밀번호를 입력하세요.");
    }
    let auth = format!("Basic {}", STANDARD.encode(format!("{user}:{pass}")));
    let r = match state.router.call(&auth, Method::GET, "system/identity", None).await {
        Ok(r) => r,
        Err(_) => return login_error(&format!("라우터({})에 연결할 수 없습니다.", state.router.base())),
    };
    if r.status == 401 {
        state.sessions.record_failure(&ip);
        return login_error("사용자 이름 또는 비밀번호가 맞지 않습니다.");
    }
    if r.status != 200 {
        return login_error(&format!("라우터 응답 오류 ({})", r.status));
    }
    let sid = state.sessions.create(user.clone(), auth);
    state.sessions.clear_failures(&ip);
    println!("{}", json!({ "event": "login", "user": user, "ip": ip }));
    let mut res = StatusCode::NO_CONTENT.into_response();
    let h = res.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&session_cookie(&state, &headers, &sid, state.sessions.max_age().as_secs())) {
        h.insert(header::SET_COOKIE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&safe_next(form.get("next"))) {
        h.insert("hx-redirect", v);
    }
    res
}

async fn logout(State(state): State<Arc<AppState>>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Response {
    if !is_htmx(&headers) {
        return Redirect::to("/login").into_response();
    }
    let sid = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).and_then(|raw| {
        raw.split(';').find_map(|p| {
            p.split_once('=')
                .filter(|(k, _)| k.trim() == COOKIE)
                .map(|(_, v)| v.trim().to_string())
        })
    });
    if let Some(s) = sid.and_then(|sid| state.sessions.remove(&sid)) {
        println!("{}", json!({ "event": "logout", "user": s.user, "ip": client_ip(&headers, addr) }));
    }
    let mut res = StatusCode::NO_CONTENT.into_response();
    let h = res.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&session_cookie(&state, &headers, "", 0)) {
        h.insert(header::SET_COOKIE, v);
    }
    h.insert("hx-redirect", HeaderValue::from_static("/login"));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_must_be_local() {
        assert_eq!(safe_next(Some(&"/wan?x=1".to_string())), "/wan?x=1");
        assert_eq!(safe_next(Some(&"//evil.example".to_string())), "/");
        assert_eq!(safe_next(Some(&"https://evil.example".to_string())), "/");
        assert_eq!(safe_next(None), "/");
        assert_eq!(safe_next(Some(&"/\r\nx".to_string())), "/");
    }
}
