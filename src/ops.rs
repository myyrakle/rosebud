//! 라우터에 쓰는 동작. 모든 쓰기는 바꾸기 전 값과 함께 변경 기록에 남기고, 기록으로 되돌릴 수 있다.

use reqwest::Method;
use serde_json::{Map, Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{AppState, journal::Entry, router::Reply};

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

/// 누가(user) 어떤 계정으로(auth) 쓰는지.
pub struct Actor<'a> {
    pub user: &'a str,
    pub auth: &'a str,
}

/// `table/*id` 형태의 경로면 (table, id).
pub fn record_path(p: &str) -> Option<(&str, &str)> {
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
        Some(Value::Object(o)) if o.contains_key("password") || o.contains_key("private-key") => {
            let mut o = o.clone();
            for k in ["password", "private-key"] {
                if o.contains_key(k) {
                    o.insert(k.into(), json!("••••"));
                }
            }
            Value::Object(o)
        }
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

/// 라우터 오류 응답에서 사람이 읽을 메시지.
pub fn error_message(r: &Reply) -> String {
    let detail = r.json.get("detail").and_then(Value::as_str);
    let message = r.json.get("message").and_then(Value::as_str);
    detail
        .or(message)
        .map(str::to_string)
        .unwrap_or_else(|| format!("HTTP {}", r.status))
}

/// 쓰기 요청을 보내고 변경 기록에 남긴다. 성공하면 기록 id 도 돌려준다.
pub async fn write(
    state: &AppState,
    who: &Actor<'_>,
    method: Method,
    p: &str,
    body: Option<&Value>,
    label: Option<String>,
) -> Result<(Reply, Option<String>), String> {
    let get = |path: String| async move { state.router.call(who.auth, Method::GET, &path, None).await };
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
    let sent = state.router.call(who.auth, method.clone(), p, body).await;
    let ok = matches!(&sent, Ok(r) if (200..300).contains(&r.status));
    let error = match &sent {
        Ok(r) if !ok => r.json.clone(),
        Ok(_) => Value::Null,
        // 보내지 못한 요청도 실패로 남긴다(적용됐는지 모르는 상태를 기록에서 볼 수 있게).
        Err(e) => json!({ "message": format!("라우터에 보내지 못함: {e}") }),
    };
    let id = uuid::Uuid::new_v4().to_string();
    let entry = Entry {
        id: id.clone(),
        ts: OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default(),
        user: who.user.to_string(),
        method: method.to_string(),
        path: p.to_string(),
        body: redact(body),
        before,
        after: match &sent {
            Ok(r) if ok => r.json.clone(),
            _ => Value::Null,
        },
        ok,
        error,
        label,
        undone: false,
    };
    let logged = state.journal.append(&entry).await;
    let r = sent.map_err(|e| e.to_string())?;
    match logged {
        Ok(()) => Ok((r, ok.then_some(id))),
        Err(e) if ok => {
            // 라우터에는 이미 적용됐다. 실패로 알리면 사용자가 같은 변경을 다시 보낼 수 있어 성공으로 돌려주되 되돌리기 id 는 없다.
            eprintln!("변경은 적용됐지만 기록을 쓰지 못함: {e}");
            Ok((r, None))
        }
        Err(e) => Err(format!("변경 기록을 쓸 수 없음: {e}")),
    }
}

/// 기록 하나를 반대 요청으로 되돌린다. 되돌리기 자체도 새 기록으로 남는다.
pub async fn undo(state: &AppState, who: &Actor<'_>, id: &str) -> Result<Option<String>, String> {
    let entries = state.journal.read().await.map_err(|e| format!("변경 기록을 읽을 수 없음: {e}"))?;
    let entry = entries.into_iter().find(|e| e.id == id).ok_or("기록을 찾을 수 없음")?;
    if !entry.ok || entry.undone {
        return Err("되돌릴 수 없는 기록".into());
    }
    // 같은 기록을 동시에 두 번 되돌리지 않게 먼저 차지한다. 성공하면 이 프로세스가 끝날 때까지 놓지 않는다
    // (되돌림 표시를 쓰지 못해도 다시 되돌리지 않게).
    if !state.journal.claim(id) {
        return Err("이미 되돌리는 중이거나 되돌린 기록".into());
    }
    let result = undo_claimed(state, who, id, &entry).await;
    if result.is_err() {
        state.journal.release(id);
    }
    result
}

async fn undo_claimed(state: &AppState, who: &Actor<'_>, id: &str, entry: &Entry) -> Result<Option<String>, String> {
    let label = Some(format!("되돌리기: {}", entry.label.as_deref().unwrap_or(&entry.path)));
    let is_set = entry.method == "PATCH" || (entry.method == "POST" && entry.path.ends_with("/set"));
    let (r, change_id) = if is_set && !entry.before.is_null() {
        let mut revert = Map::new();
        if let Some(fields) = entry.body.as_object() {
            for k in fields.keys() {
                revert.insert(k.clone(), entry.before.get(k).cloned().unwrap_or(json!("")));
            }
        }
        let method = Method::from_bytes(entry.method.as_bytes()).unwrap_or(Method::PATCH);
        write(state, who, method, &entry.path, Some(&Value::Object(revert)), label).await?
    } else if entry.method == "PUT"
        && let Some(rid) = entry.after.get(".id").and_then(Value::as_str)
    {
        write(state, who, Method::DELETE, &format!("{}/{rid}", entry.path), None, label).await?
    } else if entry.method == "DELETE" && !entry.before.is_null() {
        let table = record_path(&entry.path).map(|(t, _)| t).unwrap_or(&entry.path);
        write(state, who, Method::PUT, table, Some(&writable_fields(&entry.before)), label).await?
    } else {
        return Err("이 종류의 변경은 되돌릴 수 없음".into());
    };
    if !(200..300).contains(&r.status) {
        return Err(error_message(&r));
    }
    // 되돌리기는 이미 적용됐다. 표시를 못 써도 실패로 알리지 않는다(차지한 상태로 남아 다시 되돌리지 않는다).
    if let Err(e) = state.journal.mark_undone(id).await {
        eprintln!("되돌림 표시 실패: {e}");
    }
    Ok(change_id)
}

/// WireGuard 키 한 쌍(공개, 개인). 개인 키는 저장하지 않는다.
pub fn wg_keypair() -> (String, String) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).expect("난수를 만들 수 없음");
    let private = x25519_dalek::StaticSecret::from(secret);
    let public = x25519_dalek::PublicKey::from(&private);
    (STANDARD.encode(public.as_bytes()), STANDARD.encode(private.to_bytes()))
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
    fn redact_hides_secrets() {
        assert_eq!(
            redact(Some(&json!({ "name": "a", "password": "x" }))),
            json!({ "name": "a", "password": "••••" })
        );
        assert_eq!(redact(Some(&json!({ "private-key": "k" }))), json!({ "private-key": "••••" }));
    }

    #[test]
    fn keypair_is_valid_base64() {
        let (p, s) = wg_keypair();
        assert_eq!(p.len(), 44);
        assert_eq!(s.len(), 44);
    }
}
