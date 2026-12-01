// Response 를 Err 로 바로 돌려주는 핸들러 보조 함수가 많아 크기 경고는 끈다.
#![allow(clippy::result_large_err)]

use std::{net::SocketAddr, sync::Arc};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use serde_json::{Map, Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{AppState, assets, journal::Entry, router::Reply, session::Session};

const COOKIE: &str = "rosebud_sid";
/// 쓰기 요청에 붙어야 하는 헤더 값. 다른 사이트가 쿠키만으로 쓰기 요청을 보내는 것을 막는다.
const CLIENT_MARK: &str = "rosebud";

/// 라우터 기록에서 다시 쓸 수 없는(라우터가 계산하는) 필드. 삭제를 되돌릴 때 뺀다.
const READONLY_KEYS: &[&str] = &[
    ".id",
    ".nextid",
    ".about",
    "dynamic",
    "invalid",
    "bytes",
    "packets",
    "running",
    "active",
    "inactive",
    "static",
    "immediate-gw",
    "actual-interface",
    "network",
    "status",
    "last-seen",
    "expires-after",
    "active-address",
    "active-mac-address",
    "active-client-id",
    "active-server",
    "host-name",
    "radius",
    "blocked",
    "class-id",
    "agent-circuit-id",
    "agent-remote-id",
    "creation-time",
    "rx",
    "tx",
    "last-handshake",
    "current-endpoint-address",
    "current-endpoint-port",
    "scope",
    "target-scope",
    "slave",
    "actual-mtu",
    "l2mtu",
    "max-l2mtu",
    "mac-address-default",
    "default-name",
    "connect",
    "hw-offloaded",
    "ecmp",
    "hw-offload",
    "debug-info",
    "public-key-calculated",
    "timeout",
    "routing-mark",
];

type S = State<Arc<AppState>>;

fn send(status: u16, body: Value) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut res = (status, body.to_string()).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn with_header(mut res: Response, name: &'static str, value: &str) -> Response {
    if let Ok(v) = HeaderValue::from_str(value) {
        res.headers_mut().insert(name, v);
    }
    res
}

fn message(status: u16, msg: impl Into<String>) -> Response {
    send(status, json!({ "message": msg.into() }))
}

/// 라우터의 401 은 세션 만료와 헷갈리지 않게 502 로 바꿔 돌려준다.
fn relay(r: &Reply) -> u16 {
    if r.status == 401 { 502 } else { r.status }
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (k, v) = part.split_once('=')?;
        (k.trim() == name).then(|| percent_decode_str(v.trim()).decode_utf8_lossy().into_owned())
    })
}

fn set_cookie(state: &AppState, headers: &HeaderMap, value: &str, max_age: u64) -> String {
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

fn parse_body(bytes: &Bytes) -> Result<Option<Value>, Response> {
    if bytes.is_empty() {
        return Ok(None);
    }
    serde_json::from_slice(bytes)
        .map(Some)
        .map_err(|_| message(400, "요청 본문이 올바른 JSON 이 아닙니다"))
}

fn now() -> String {
    OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default()
}

/// `table/*id` 형태의 경로면 (table, id) 를 돌려준다.
fn record_path(p: &str) -> Option<(&str, &str)> {
    let (table, tail) = p.rsplit_once('/')?;
    tail.starts_with('*').then_some((table, tail))
}

fn writable_fields(record: &Value) -> Value {
    let out: Map<String, Value> = record
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| !READONLY_KEYS.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    Value::Object(out)
}

fn redact(body: Option<&Value>) -> Value {
    match body {
        Some(Value::Object(o)) if o.contains_key("password") => {
            let mut o = o.clone();
            o.insert("password".into(), json!("••••"));
            Value::Object(o)
        }
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

pub async fn healthz() -> Response {
    send(200, json!({ "ok": true }))
}

pub async fn login(State(state): S, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap, body: Bytes) -> Response {
    let ip = client_ip(&headers, addr);
    if state.sessions.too_many_attempts(&ip) {
        return message(429, "로그인 시도가 너무 많습니다. 10분 뒤 다시 시도하세요.");
    }
    let body = match parse_body(&body) {
        Ok(b) => b.unwrap_or(Value::Null),
        Err(res) => return res,
    };
    let user = body.get("user").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let pass = body.get("pass").and_then(Value::as_str).unwrap_or("");
    if user.is_empty() || pass.is_empty() {
        return message(400, "사용자 이름과 비밀번호를 입력하세요.");
    }
    let auth = format!("Basic {}", STANDARD.encode(format!("{user}:{pass}")));
    let r = match state.router.call(&auth, Method::GET, "system/identity", None).await {
        Ok(r) => r,
        Err(_) => return message(502, format!("라우터({})에 연결할 수 없습니다.", state.router.base())),
    };
    if r.status == 401 {
        state.sessions.record_failure(&ip);
        return message(401, "사용자 이름 또는 비밀번호가 맞지 않습니다.");
    }
    if r.status != 200 {
        return message(502, format!("라우터 응답 오류 ({})", r.status));
    }
    let sid = state.sessions.create(user.clone(), auth);
    state.sessions.clear_failures(&ip);
    println!("{}", json!({ "event": "login", "user": user, "ip": ip }));
    let res = send(200, json!({ "user": user, "identity": r.json.get("name") }));
    with_header(
        res,
        "set-cookie",
        &set_cookie(&state, &headers, &sid, state.sessions.max_age().as_secs()),
    )
}

pub async fn logout(State(state): S, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap) -> Response {
    if let Some(sid) = cookie(&headers, COOKIE)
        && let Some(s) = state.sessions.remove(&sid)
    {
        println!("{}", json!({ "event": "logout", "user": s.user, "ip": client_ip(&headers, addr) }));
    }
    with_header(send(200, json!({ "ok": true })), "set-cookie", &set_cookie(&state, &headers, "", 0))
}

/// `/api/*`, `/_local/*` 는 세션이 있어야 하고, 쓰기 요청은 CLIENT_MARK 헤더가 있어야 한다.
fn authorize(state: &AppState, method: &Method, headers: &HeaderMap) -> Result<Session, Response> {
    let session = cookie(headers, COOKIE)
        .and_then(|sid| state.sessions.get(&sid))
        .ok_or_else(|| send(401, json!({ "code": "session", "message": "로그인이 필요합니다." })))?;
    if method != Method::GET && headers.get("x-requested-with").and_then(|v| v.to_str().ok()) != Some(CLIENT_MARK) {
        return Err(message(403, "forbidden"));
    }
    Ok(session)
}

pub async fn session_info(State(state): S, method: Method, headers: HeaderMap) -> Response {
    match authorize(&state, &method, &headers) {
        Ok(s) => send(
            200,
            json!({ "user": s.user, "router": state.router.base(), "idleMinutes": state.sessions.idle().as_secs() / 60 }),
        ),
        Err(res) => res,
    }
}

/// 라우터 `/rest/*` 대리 호출. 읽기는 그대로 넘기고, 쓰기는 변경 기록에 남긴다.
pub async fn proxy(State(state): S, method: Method, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let session = match authorize(&state, &method, &headers) {
        Ok(s) => s,
        Err(res) => return res,
    };
    let raw = uri.path().strip_prefix("/api/").unwrap_or("");
    let path = percent_decode_str(raw).decode_utf8_lossy().into_owned();
    if path.split('/').any(|seg| seg == ".." || seg == ".") {
        return message(400, "잘못된 경로");
    }
    let target = match uri.query() {
        Some(q) => format!("{path}?{q}"),
        None => path.clone(),
    };
    let body = match parse_body(&body) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let last = path.rsplit('/').next().unwrap_or("");
    let read_only = method == Method::GET || (method == Method::POST && matches!(last, "monitor-traffic" | "print" | "ping"));
    if read_only {
        return match state.router.call(&session.auth, method, &target, body.as_ref()).await {
            Ok(r) => send(relay(&r), r.json),
            Err(e) => message(502, e.to_string()),
        };
    }
    let label = headers
        .get("x-change-label")
        .and_then(|v| v.to_str().ok())
        .map(|v| percent_decode_str(v).decode_utf8_lossy().into_owned());
    match write(&state, &session, method, &target, body.as_ref(), label).await {
        Ok((r, change_id)) => {
            let res = send(relay(&r), r.json);
            match change_id {
                Some(id) => with_header(res, "x-change-id", &id),
                None => res,
            }
        }
        Err(e) => message(502, e),
    }
}

/// 쓰기 요청을 보내고, 바꾸기 전 값과 함께 변경 기록에 남긴다.
async fn write(
    state: &AppState,
    session: &Session,
    method: Method,
    p: &str,
    body: Option<&Value>,
    label: Option<String>,
) -> Result<(Reply, Option<String>), String> {
    let get = |path: String| async move { state.router.call(&session.auth, Method::GET, &path, None).await };
    let mut before = Value::Null;
    if record_path(p).is_some() && (method == Method::PATCH || method == Method::DELETE) {
        if let Ok(cur) = get(p.to_string()).await
            && cur.status == 200
        {
            before = cur.json;
        }
    } else if method == Method::POST
        && p.ends_with("/set")
        && body.and_then(|b| b.get(".id")).is_none()
        && let Ok(cur) = get(p[..p.len() - 4].to_string()).await
        && cur.status == 200
        && cur.json.is_object()
    {
        before = cur.json;
    }
    let r = state
        .router
        .call(&session.auth, method.clone(), p, body)
        .await
        .map_err(|e| e.to_string())?;
    let ok = (200..300).contains(&r.status);
    let id = uuid::Uuid::new_v4().to_string();
    let entry = Entry {
        id: id.clone(),
        ts: now(),
        user: session.user.clone(),
        method: method.to_string(),
        path: p.to_string(),
        body: redact(body),
        before,
        after: if ok { r.json.clone() } else { Value::Null },
        ok,
        error: if ok { Value::Null } else { r.json.clone() },
        label,
        undone: false,
    };
    state
        .journal
        .append(&entry)
        .await
        .map_err(|e| format!("변경 기록을 쓸 수 없음: {e}"))?;
    Ok((r, ok.then_some(id)))
}

pub async fn changes(State(state): S, method: Method, headers: HeaderMap) -> Response {
    if let Err(res) = authorize(&state, &method, &headers) {
        return res;
    }
    match state.journal.read().await {
        Ok(mut entries) => {
            entries.reverse();
            send(200, serde_json::to_value(entries).unwrap_or_default())
        }
        Err(e) => message(500, format!("변경 기록을 읽을 수 없음: {e}")),
    }
}

/// 기록 하나를 반대 요청으로 되돌린다. 되돌리기 자체도 새 기록으로 남는다.
pub async fn undo(State(state): S, method: Method, headers: HeaderMap, body: Bytes) -> Response {
    let session = match authorize(&state, &method, &headers) {
        Ok(s) => s,
        Err(res) => return res,
    };
    let id = match parse_body(&body) {
        Ok(b) => b
            .and_then(|b| b.get("id").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default(),
        Err(res) => return res,
    };
    let entries = match state.journal.read().await {
        Ok(e) => e,
        Err(e) => return message(500, format!("변경 기록을 읽을 수 없음: {e}")),
    };
    let Some(entry) = entries.into_iter().find(|e| e.id == id) else {
        return message(404, "기록을 찾을 수 없음");
    };
    if !entry.ok || entry.undone {
        return message(400, "되돌릴 수 없는 기록");
    }
    let label = Some(format!("되돌리기: {}", entry.label.as_deref().unwrap_or(&entry.path)));
    let is_set = entry.method == "PATCH" || (entry.method == "POST" && entry.path.ends_with("/set"));
    let result = if is_set && !entry.before.is_null() {
        let mut revert = Map::new();
        if let Some(fields) = entry.body.as_object() {
            for k in fields.keys() {
                revert.insert(k.clone(), entry.before.get(k).cloned().unwrap_or(json!("")));
            }
        }
        let method = Method::from_bytes(entry.method.as_bytes()).unwrap_or(Method::PATCH);
        write(&state, &session, method, &entry.path, Some(&Value::Object(revert)), label).await
    } else if entry.method == "PUT" && entry.after.get(".id").and_then(Value::as_str).is_some() {
        let rid = entry.after[".id"].as_str().unwrap_or_default();
        write(&state, &session, Method::DELETE, &format!("{}/{rid}", entry.path), None, label).await
    } else if entry.method == "DELETE" && !entry.before.is_null() {
        let table = record_path(&entry.path).map(|(t, _)| t).unwrap_or(&entry.path);
        write(&state, &session, Method::PUT, table, Some(&writable_fields(&entry.before)), label).await
    } else {
        return message(400, "이 종류의 변경은 되돌릴 수 없음");
    };
    match result {
        Ok((r, change_id)) => {
            if (200..300).contains(&r.status)
                && let Err(e) = state.journal.mark_undone(&id).await
            {
                eprintln!("되돌림 표시 실패: {e}");
            }
            let res = send(r.status, r.json);
            match change_id {
                Some(cid) => with_header(res, "x-change-id", &cid),
                None => res,
            }
        }
        Err(e) => message(502, e),
    }
}

/// WireGuard 피어 추가용 키 한 쌍. 개인 키는 응답으로만 주고 저장하지 않는다.
pub async fn wg_keypair(State(state): S, method: Method, headers: HeaderMap) -> Response {
    if let Err(res) = authorize(&state, &method, &headers) {
        return res;
    }
    let mut secret = [0u8; 32];
    if getrandom::fill(&mut secret).is_err() {
        return message(500, "난수를 만들 수 없음");
    }
    let private = x25519_dalek::StaticSecret::from(secret);
    let public = x25519_dalek::PublicKey::from(&private);
    send(
        200,
        json!({ "publicKey": STANDARD.encode(public.as_bytes()), "privateKey": STANDARD.encode(private.to_bytes()) }),
    )
}

pub async fn not_found_api() -> Response {
    message(404, "not found")
}

pub async fn web(uri: Uri) -> Response {
    assets::serve(uri).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_path_splits_id() {
        assert_eq!(record_path("ip/dhcp-server/lease/*1A"), Some(("ip/dhcp-server/lease", "*1A")));
        assert_eq!(record_path("ip/dhcp-server/lease"), None);
    }

    #[test]
    fn writable_fields_drops_computed() {
        let v = writable_fields(&json!({ ".id": "*1", "address": "10.0.0.2", "dynamic": "false", "comment": "nas" }));
        assert_eq!(v, json!({ "address": "10.0.0.2", "comment": "nas" }));
    }

    #[test]
    fn redact_hides_password() {
        assert_eq!(
            redact(Some(&json!({ "name": "a", "password": "x" }))),
            json!({ "name": "a", "password": "••••" })
        );
    }
}
