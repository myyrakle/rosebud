//! 화면 공용 부품: 요청 맥락(Ctx), 레이아웃 데이터(Shell), 응답 도우미, 템플릿에서 부르는 컴포넌트.
//!
//! 화면 규칙(페이지를 새로 만들 때):
//! - 페이지 GET 은 전체 HTML(레이아웃 포함)을 돌려준다. 사이드바 링크는 hx-boost 로 body 만 바뀐다.
//! - 실시간 갱신 영역은 `hx-get=".../frag/..." hx-trigger="every Ns" hx-swap="outerHTML"` 로 조각만 다시 받는다.
//! - 쓰기 동작은 htmx POST 로 보내고, 핸들러는 `ctx.change(...)` 후 [`changed`]/[`failed`] 를 돌려준다.
//!   그러면 알림(되돌리기 버튼 포함)이 뜨고, 모달이 닫히고, 지금 페이지의 #content 가 다시 그려진다.
//! - 입력 창은 [`form::FormDialog`] 를 `#modal` 에 넣어 띄운다. 확인은 `hx-confirm` (+ data-confirm-message 등).

pub mod c;
pub mod chart;
pub mod fmt;
pub mod form;
pub mod icons;

use std::sync::Arc;

use askama::Template;
use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    response::{IntoResponse, Redirect, Response},
};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};

use crate::{
    AppState,
    model::{self, Row},
    ops::{self, Actor},
    session::Session,
};

pub const COOKIE: &str = "rosebud_sid";

/// 템플릿에 그대로 넣는(이스케이프하지 않는) HTML. 컴포넌트 함수가 돌려준다.
pub struct Raw(pub String);

impl std::fmt::Display for Raw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl askama::filters::HtmlSafe for Raw {}

/// HTML 텍스트·속성 이스케이프.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// URL 쿼리 값 인코딩.
pub fn urlenc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// 라우터 호출 실패. 페이지는 오류 카드를, htmx 요청은 오류 알림을 보여 준다.
#[derive(Debug)]
pub struct UiError(pub String);

impl From<String> for UiError {
    fn from(s: String) -> Self {
        UiError(s)
    }
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage<'a> {
    message: &'a str,
}

impl IntoResponse for UiError {
    fn into_response(self) -> Response {
        let body = ErrorPage { message: &self.0 }.render().unwrap_or_else(|_| esc(&self.0));
        (StatusCode::BAD_GATEWAY, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response()
    }
}

pub type Page = Result<Response, UiError>;

/// 템플릿을 HTML 응답으로.
pub fn render(t: impl Template) -> Response {
    match t.render() {
        Ok(html) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            html,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("템플릿 오류: {e}")).into_response(),
    }
}

/// 한 요청의 맥락: 로그인한 사용자와, 그 계정으로 라우터를 부르는 도우미.
pub struct Ctx {
    pub state: Arc<AppState>,
    pub sid: String,
    pub session: Session,
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (k, v) = part.split_once('=')?;
        (k.trim() == name).then(|| percent_decode_str(v.trim()).decode_utf8_lossy().into_owned())
    })
}

/// 로그인 뒤 돌아갈 곳을 담은 로그인 주소.
/// htmx 요청(자동 갱신 조각 등)이면 요청 주소가 아니라 지금 보고 있는 화면(`HX-Current-URL`)으로 돌아간다.
fn login_url(method: &Method, uri: &axum::http::Uri, headers: &HeaderMap) -> String {
    let next = if is_htmx(headers) {
        headers
            .get("hx-current-url")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<axum::http::Uri>().ok())
            .and_then(|u| u.path_and_query().map(|p| p.as_str().to_string()))
    } else if method == Method::GET {
        uri.path_and_query().map(|p| p.as_str().to_string())
    } else {
        None
    };
    match next {
        Some(n) if n != "/" && !n.starts_with("/login") => format!("/login?next={}", urlenc(&n)),
        _ => "/login".into(),
    }
}

pub fn is_htmx(headers: &HeaderMap) -> bool {
    headers.get("hx-request").and_then(|v| v.to_str().ok()) == Some("true")
}

impl FromRequestParts<Arc<AppState>> for Ctx {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        let htmx = is_htmx(&parts.headers);
        let found = cookie(&parts.headers, COOKIE).and_then(|sid| state.sessions.get(&sid).map(|s| (sid, s)));
        let Some((sid, session)) = found else {
            let to = login_url(&parts.method, &parts.uri, &parts.headers);
            return Err(if htmx {
                let mut r = StatusCode::NO_CONTENT.into_response();
                r.headers_mut().insert(
                    "hx-redirect",
                    HeaderValue::from_str(&to).unwrap_or(HeaderValue::from_static("/login")),
                );
                r
            } else {
                Redirect::to(&to).into_response()
            });
        };
        // 쓰기 요청은 htmx 헤더가 있어야 한다. 다른 사이트에서 폼으로 보내는 요청은 이 헤더를 붙일 수 없다.
        if parts.method != Method::GET && !htmx {
            return Err((StatusCode::FORBIDDEN, "forbidden").into_response());
        }
        Ok(Ctx {
            state: state.clone(),
            sid,
            session,
        })
    }
}

impl Ctx {
    fn actor(&self) -> Actor<'_> {
        Actor {
            user: &self.session.user,
            auth: &self.session.auth,
        }
    }

    async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value, UiError> {
        check_path(path)?;
        let r = self
            .state
            .router
            .call(&self.session.auth, method, path, body)
            .await
            .map_err(|_| UiError(format!("라우터({})에 연결할 수 없습니다.", self.state.router.base())))?;
        if (200..300).contains(&r.status) {
            Ok(r.json)
        } else if r.status == 401 {
            Err(UiError("라우터가 이 계정의 요청을 거부했습니다(권한 또는 비밀번호 변경).".into()))
        } else {
            Err(UiError(ops::error_message(&r)))
        }
    }

    /// 읽기(GET). 경로는 `/rest/` 뒤 부분, 쿼리 포함 가능.
    pub async fn get(&self, path: &str) -> Result<Value, UiError> {
        self.call(Method::GET, path, None).await
    }

    pub async fn list(&self, path: &str) -> Result<Vec<Row>, UiError> {
        self.get(path).await.map(model::rows)
    }

    pub async fn one(&self, path: &str) -> Result<Row, UiError> {
        self.get(path).await.map(model::row)
    }

    /// 읽기 명령(POST print / monitor-traffic / ping 등). 변경 기록에 남지 않는다.
    pub async fn cmd(&self, path: &str, body: Value) -> Result<Value, UiError> {
        self.call(Method::POST, path, Some(&body)).await
    }

    /// 쓰기. 변경 기록에 남기고, 성공하면 기록 id(되돌리기용)를 돌려준다.
    pub async fn change(&self, method: Method, path: &str, body: Option<Value>, label: &str) -> Result<Option<String>, UiError> {
        check_path(path)?;
        let (r, id) = ops::write(&self.state, &self.actor(), method, path, body.as_ref(), Some(label.to_string()))
            .await
            .map_err(UiError)?;
        if (200..300).contains(&r.status) {
            Ok(id)
        } else {
            Err(UiError(ops::error_message(&r)))
        }
    }

    pub async fn undo(&self, id: &str) -> Result<Option<String>, UiError> {
        ops::undo(&self.state, &self.actor(), id).await.map_err(UiError)
    }

    /// 레이아웃(사이드바)에 필요한 값. 실패해도 페이지는 그린다.
    pub async fn shell(&self, active: &'static str) -> Shell {
        let (identity, resource) = tokio::join!(self.one("system/identity"), self.one("system/resource"));
        use model::RowExt;
        Shell {
            active,
            user: self.session.user.clone(),
            connected: identity.is_ok(),
            identity: identity
                .as_ref()
                .map(|r| r.s("name").to_string())
                .unwrap_or_else(|_| "라우터".into()),
            board: resource
                .as_ref()
                .map(|r| r.s("board-name").to_string())
                .unwrap_or_else(|_| "연결 안 됨".into()),
        }
    }
}

/// 라우터 경로 검사. 요청에서 온 id 가 경로에 들어가므로 `/rest` 밖으로 나가는 조각을 막는다.
pub fn check_path(path: &str) -> Result<(), UiError> {
    let p = path.split('?').next().unwrap_or("");
    if p.chars().any(char::is_control) || p.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err(UiError(format!("잘못된 경로: {}", p.escape_debug())));
    }
    Ok(())
}

/// RouterOS 기록 id(`*` + 16진수) 검사.
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix('*')
        .is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// 사이드바 데이터.
pub struct Shell {
    pub active: &'static str,
    pub user: String,
    pub identity: String,
    pub board: String,
    pub connected: bool,
}

pub struct NavItem {
    pub href: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
}

pub const NAV_MAIN: &[NavItem] = &[
    NavItem {
        href: "/",
        label: "개요",
        icon: "layout-dashboard",
    },
    NavItem {
        href: "/devices",
        label: "기기",
        icon: "monitor",
    },
    NavItem {
        href: "/wan",
        label: "인터넷 회선",
        icon: "globe",
    },
    NavItem {
        href: "/vpn",
        label: "VPN",
        icon: "waypoints",
    },
    NavItem {
        href: "/ports",
        label: "포트포워딩",
        icon: "cable",
    },
    NavItem {
        href: "/firewall",
        label: "방화벽",
        icon: "shield",
    },
    NavItem {
        href: "/logs",
        label: "로그",
        icon: "activity",
    },
    NavItem {
        href: "/system",
        label: "시스템",
        icon: "settings-2",
    },
];
pub const NAV_MORE: &[NavItem] = &[
    NavItem {
        href: "/raw",
        label: "고급 설정",
        icon: "wrench",
    },
    NavItem {
        href: "/changes",
        label: "변경 기록",
        icon: "history",
    },
];

impl Shell {
    pub fn is_active(&self, href: &str) -> bool {
        self.active == href
    }
    pub fn nav_main(&self) -> &'static [NavItem] {
        NAV_MAIN
    }
    pub fn nav_more(&self) -> &'static [NavItem] {
        NAV_MORE
    }
}

// ---------- 응답 도우미 ----------

/// HX-Trigger 값은 헤더라 ASCII 만 안전하다. 한글은 \uXXXX 로 바꾼다.
fn ascii_json(v: &Value) -> String {
    let mut out = String::new();
    for c in v.to_string().chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

/// 본문 없이 이벤트만 보내는 응답.
pub fn trigger(events: Value) -> Response {
    let mut r = StatusCode::OK.into_response();
    let h = r.headers_mut();
    h.insert("hx-reswap", HeaderValue::from_static("none"));
    if let Ok(v) = HeaderValue::from_str(&ascii_json(&events)) {
        h.insert("hx-trigger", v);
    }
    r
}

/// 쓰기 성공: "<label> 완료" 알림(되돌리기 버튼), 모달 닫기, 지금 페이지 다시 그리기.
pub fn changed(label: &str, change_id: Option<String>) -> Response {
    trigger(json!({ "toast": { "kind": "ok", "msg": format!("{label} 완료"), "undo": change_id }, "closeModal": true, "changed": true }))
}

/// 쓰기 실패: 오류 알림 + 페이지를 다시 그려 스위치 등을 실제 상태로 돌린다.
/// 모달은 다시 그리는 영역(.shell) 밖이라 그대로 남는다(입력값을 고쳐 다시 보내게).
pub fn failed(label: &str, err: UiError) -> Response {
    trigger(json!({ "toast": { "kind": "bad", "msg": format!("{label} 실패"), "desc": err.0 }, "changed": true }))
}

/// `ctx.change` 결과를 바로 응답으로.
pub fn done(label: &str, r: Result<Option<String>, UiError>) -> Response {
    match r {
        Ok(id) => changed(label, id),
        Err(e) => failed(label, e),
    }
}

pub fn toast(kind: &str, msg: &str, desc: Option<&str>) -> Response {
    trigger(json!({ "toast": { "kind": kind, "msg": msg, "desc": desc } }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_ids() {
        assert!(check_path("ip/service/*1").is_ok());
        assert!(check_path("ip/route?dst-address=0.0.0.0/0").is_ok());
        assert!(check_path("ip/service/..").is_err());
        assert!(check_path("ip/../user").is_err());
        assert!(check_path("ip/\nx").is_err());
        assert!(valid_id("*1A") && !valid_id("*") && !valid_id("1") && !valid_id("*1/.."));
    }

    #[test]
    fn login_returns_to_current_screen() {
        let h = |pairs: &[(&'static str, &'static str)]| {
            let mut m = HeaderMap::new();
            for (k, v) in pairs {
                m.insert(*k, HeaderValue::from_static(v));
            }
            m
        };
        let frag: axum::http::Uri = "/devices/frag?f=all&q=a".parse().unwrap();
        // 자동 갱신 조각이 세션 만료를 만나면 조각 주소가 아니라 보던 화면으로 돌아간다.
        let hx = h(&[("hx-request", "true"), ("hx-current-url", "http://127.0.0.1:8090/devices?q=a")]);
        assert_eq!(login_url(&Method::GET, &frag, &hx), "/login?next=%2Fdevices%3Fq%3Da");
        assert_eq!(login_url(&Method::GET, &frag, &h(&[("hx-request", "true")])), "/login");
        let page: axum::http::Uri = "/wan".parse().unwrap();
        assert_eq!(login_url(&Method::GET, &page, &HeaderMap::new()), "/login?next=%2Fwan");
        assert_eq!(login_url(&Method::POST, &page, &HeaderMap::new()), "/login");
    }
}
