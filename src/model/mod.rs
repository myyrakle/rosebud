//! RouterOS REST 응답을 화면에서 쓰기 좋은 모양으로 바꾸는 코드. 화면 템플릿과 무관하게 테스트할 수 있게 둔다.

pub mod device_kind;
pub mod logs;
pub mod peer;
pub mod rules;
pub mod schema;
pub mod wan;

use serde_json::{Map, Value};

/// RouterOS 기록 하나. 값은 거의 다 문자열이고, 필드 순서는 라우터가 준 그대로다.
pub type Row = Map<String, Value>;

pub trait RowExt {
    /// 문자열 값. 없거나 문자열이 아니면 "".
    fn s(&self, key: &str) -> &str;
    /// RouterOS 참 값("true"/"yes"/true).
    fn truthy(&self, key: &str) -> bool;
    fn id(&self) -> &str {
        self.s(".id")
    }
    fn num(&self, key: &str) -> f64 {
        self.s(key).parse().unwrap_or(0.0)
    }
}

impl RowExt for Row {
    fn s(&self, key: &str) -> &str {
        match self.get(key) {
            Some(Value::String(s)) => s,
            _ => "",
        }
    }
    fn truthy(&self, key: &str) -> bool {
        truthy(self.get(key))
    }
    fn num(&self, key: &str) -> f64 {
        match self.get(key) {
            Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
            Some(Value::String(s)) => s.parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }
}

pub fn truthy(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Bool(true))) || matches!(v, Some(Value::String(s)) if s == "true" || s == "yes")
}

/// 배열 응답을 기록 목록으로. 배열이 아니면 빈 목록.
pub fn rows(v: Value) -> Vec<Row> {
    match v {
        Value::Array(a) => a
            .into_iter()
            .filter_map(|x| match x {
                Value::Object(o) => Some(o),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// 객체 응답을 기록 하나로. 객체가 아니면 빈 기록.
pub fn row(v: Value) -> Row {
    match v {
        Value::Object(o) => o,
        _ => Row::new(),
    }
}

/// 상태 색. CSS 클래스 이름과 같다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Bad,
    Idle,
}

impl Tone {
    pub fn class(self) -> &'static str {
        match self {
            Tone::Ok => "ok",
            Tone::Warn => "warn",
            Tone::Bad => "bad",
            Tone::Idle => "idle",
        }
    }
}

impl std::fmt::Display for Tone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.class())
    }
}
