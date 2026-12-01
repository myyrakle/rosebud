//! 입력 창(모달 폼). 핸들러가 [`FormDialog`] 를 만들어 돌려주면 `#modal` 에 들어가 열린다.
//! 제출은 `hx-post` 로 `action` 에 보내고, 받는 쪽은 `Form<HashMap<String, String>>` 으로 읽는다.
//! 토글은 켜졌을 때만 "on" 이 오므로 [`flag`] 로 읽는다.

use std::collections::HashMap;

use askama::Template;
use axum::response::Response;

/// 입력 후보: (값, 설명, 고르면 비어 있는 다른 칸에 채울 (이름, 값)들).
pub type Suggestion = (String, String, Vec<(String, String)>);

#[derive(Clone, Default)]
pub enum Kind {
    #[default]
    Text,
    Password,
    /// (값, 이름)
    Select(Vec<(String, String)>),
    #[allow(dead_code)] // 입력 창 빌더의 한 종류(템플릿이 처리한다)
    Textarea(u32),
    Toggle,
}

#[derive(Clone, Default)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub value: String,
    pub placeholder: String,
    pub mono: bool,
    pub required: bool,
    /// 입력 후보(datalist): (값, 설명, 고르면 비어 있는 다른 칸에 채울 값들).
    pub suggestions: Vec<Suggestion>,
    pub hint: String,
}

impl Field {
    pub fn text(name: &str, label: &str, value: &str) -> Self {
        Field {
            name: name.into(),
            label: label.into(),
            value: value.into(),
            ..Default::default()
        }
    }
    pub fn password(name: &str, label: &str) -> Self {
        Field {
            kind: Kind::Password,
            ..Field::text(name, label, "")
        }
    }
    pub fn select(name: &str, label: &str, value: &str, options: Vec<(String, String)>) -> Self {
        Field {
            kind: Kind::Select(options),
            ..Field::text(name, label, value)
        }
    }
    #[allow(dead_code)]
    pub fn textarea(name: &str, label: &str, value: &str, rows: u32) -> Self {
        Field {
            kind: Kind::Textarea(rows),
            ..Field::text(name, label, value)
        }
    }
    pub fn toggle(name: &str, label: &str, on: bool) -> Self {
        Field {
            kind: Kind::Toggle,
            ..Field::text(name, label, if on { "on" } else { "" })
        }
    }
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn placeholder(mut self, p: &str) -> Self {
        self.placeholder = p.into();
        self
    }
    #[allow(dead_code)]
    pub fn hint(mut self, h: &str) -> Self {
        self.hint = h.into();
        self
    }
    pub fn suggest(mut self, s: Vec<Suggestion>) -> Self {
        self.suggestions = s;
        self
    }

    // 템플릿용
    pub fn id(&self) -> String {
        format!("f_{}", self.name)
    }
    pub fn is_toggle(&self) -> bool {
        matches!(self.kind, Kind::Toggle)
    }
    pub fn fill_json(fill: &[(String, String)]) -> String {
        serde_json::to_string(&fill.iter().cloned().collect::<HashMap<_, _>>()).unwrap_or_default()
    }
}

/// 한 줄에 나란히 놓을 필드들. 하나면 그냥 한 줄.
pub type FieldRow = Vec<Field>;

#[derive(Template)]
#[template(path = "partials/form_dialog.html")]
pub struct FormDialog {
    pub title: String,
    pub description: String,
    /// 제출할 URL(POST).
    pub action: String,
    pub ok_label: String,
    pub wide: bool,
    pub rows: Vec<FieldRow>,
}

impl FormDialog {
    pub fn new(title: &str, action: &str) -> Self {
        FormDialog {
            title: title.into(),
            description: String::new(),
            action: action.into(),
            ok_label: "저장".into(),
            wide: false,
            rows: Vec::new(),
        }
    }
    pub fn description(mut self, d: &str) -> Self {
        self.description = d.into();
        self
    }
    pub fn ok(mut self, l: &str) -> Self {
        self.ok_label = l.into();
        self
    }
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    pub fn field(mut self, f: Field) -> Self {
        self.rows.push(vec![f]);
        self
    }
    pub fn row(mut self, fs: Vec<Field>) -> Self {
        self.rows.push(fs);
        self
    }
    pub fn into_response(self) -> Response {
        super::render(self)
    }
}

/// 폼 값(앞뒤 공백 제거). 없으면 "".
pub fn val(form: &HashMap<String, String>, k: &str) -> String {
    form.get(k).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// 토글 값.
pub fn flag(form: &HashMap<String, String>, k: &str) -> bool {
    form.get(k).is_some_and(|v| v == "on" || v == "true")
}
