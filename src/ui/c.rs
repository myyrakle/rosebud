//! 템플릿에서 부르는 작은 컴포넌트. 모두 이스케이프된 HTML([`Raw`])을 돌려준다.
//! 템플릿 예: `{{ crate::ui::c::badge("ok", "정상") }}`, `{{ crate::ui::c::icon("cpu", "size-4") }}`.
//! askama 는 인자를 참조로 넘기기도 해서 bool·f64 인자는 `impl Borrow<_>` 로 받는다.

use super::{Raw, esc, icons};
use std::borrow::Borrow;

use crate::model::device_kind;

/// lucide 아이콘. `class` 는 크기·색 클래스(예: "size-4 text-muted-foreground").
pub fn icon(name: &str, class: &str) -> Raw {
    let body = icons::body(name).unwrap_or_else(|| {
        debug_assert!(false, "unknown icon {name}");
        ""
    });
    Raw(format!(
        r#"<svg class="icon {class}" viewBox="0 0 24 24" aria-hidden="true">{body}</svg>"#
    ))
}

/// 상태 점. tone: ok / warn / bad / idle.
pub fn dot(tone: impl std::fmt::Display) -> Raw {
    Raw(format!(r#"<span class="dot {tone}"></span>"#))
}

pub fn dot_cls(tone: impl std::fmt::Display, class: &str) -> Raw {
    Raw(format!(r#"<span class="dot {tone} {class}"></span>"#))
}

/// 둥근 상태 배지. tone 이 "idle" 이면 회색.
pub fn badge(tone: impl std::fmt::Display, text: &str) -> Raw {
    Raw(format!(r#"<span class="badge {tone}">{}</span>"#, esc(text)))
}

/// 아이콘 타일. size: "sm" / "" / "lg".
pub fn tile(icon_name: &str, tone: impl std::fmt::Display, size: &str, title: &str) -> Raw {
    Raw(format!(
        r#"<span class="tile {tone} {size}" title="{}">{}</span>"#,
        esc(title),
        icon(icon_name, "")
    ))
}

const AVATAR_HUES: [&str; 8] = [
    "#2563EB", "#7C3AED", "#0891B2", "#C2410C", "#BE185D", "#4D7C0F", "#B45309", "#0F766E",
];

/// 이름 글자 아바타 + 연결 점. size: "sm" / "".
pub fn avatar(name: &str, online: impl Borrow<bool>, size: &str) -> Raw {
    let online = *online.borrow();
    let h = name.chars().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32));
    let hue = AVATAR_HUES[(h % AVATAR_HUES.len() as u32) as usize];
    Raw(format!(
        r#"<span class="mark"><span class="avatar {size} {}" style="background:{hue}">{}</span><span class="status {}"></span></span>"#,
        if online { "" } else { "off" },
        esc(&device_kind::initials(name)),
        if online { "on" } else { "" },
    ))
}

/// 기기 아이콘 + 상태 점.
pub fn device_icon(kind: impl Borrow<device_kind::Kind>, online: impl Borrow<bool>, blocked: impl Borrow<bool>, size: &str) -> Raw {
    let (kind, online, blocked) = (*kind.borrow(), *online.borrow(), *blocked.borrow());
    let tone = if blocked {
        "bad"
    } else if online {
        "brand"
    } else {
        "idle"
    };
    let status = if blocked {
        "blocked"
    } else if online {
        "on"
    } else {
        ""
    };
    Raw(format!(
        r#"<span class="mark">{}<span class="status {status}"></span></span>"#,
        tile(kind.icon(), tone, size, kind.label())
    ))
}

/// VPN 피어 표시: 서버·기기면 아이콘, 사람이면 아바타.
pub fn peer_mark(name: &str, hint: &str, online: impl Borrow<bool>, size: &str) -> Raw {
    let online = *online.borrow();
    match device_kind::guess_peer(name, hint) {
        None => avatar(name, online, size),
        Some(kind) => {
            let tone = if online { "brand" } else { "idle" };
            Raw(format!(
                r#"<span class="mark">{}<span class="status {}"></span></span>"#,
                tile(kind.icon(), tone, if size == "sm" { "sm" } else { "" }, kind.label()),
                if online { "on" } else { "" }
            ))
        }
    }
}

/// 가로 막대. log 는 로그 눈금. color 는 CSS 색(예: "var(--chart-1)").
pub fn bar(value: impl Borrow<f64>, max: impl Borrow<f64>, log: impl Borrow<bool>, color: &str, title: &str) -> Raw {
    let (value, max, log) = (*value.borrow(), *max.borrow(), *log.borrow());
    let f = if max <= 0.0 || value <= 0.0 {
        0.0
    } else if log {
        (1.0 + value).log10() / (1.0 + max).log10()
    } else {
        value / max
    };
    let f = if value > 0.0 { f.max(0.02) } else { 0.0 };
    Raw(format!(
        r#"<div class="bar" title="{}"><div style="width:{:.1}%;background:{color}"></div></div>"#,
        esc(title),
        f * 100.0
    ))
}

/// 사용률 막대(CPU·메모리 등).
pub fn meter(value: impl Borrow<f64>, warn: f64, bad: f64) -> Raw {
    let value = *value.borrow();
    let cls = if value >= bad {
        "bad"
    } else if value >= warn {
        "warn"
    } else {
        ""
    };
    Raw(format!(
        r#"<div class="meter {cls}"><div style="width:{:.0}%"></div></div>"#,
        value.clamp(0.0, 100.0)
    ))
}

/// 여러 값의 비율 막대. parts: (이름, 값, 색).
pub fn segbar(parts: &[(String, f64, String)]) -> Raw {
    let total: f64 = parts.iter().map(|p| p.1).sum::<f64>().max(1.0);
    let inner: String = parts
        .iter()
        .filter(|p| p.1 > 0.0)
        .map(|(l, v, c)| {
            format!(
                r#"<div title="{} {v}" style="width:{:.2}%;background:{c}"></div>"#,
                esc(l),
                v / total * 100.0
            )
        })
        .collect();
    Raw(format!(r#"<div class="segbar">{inner}</div>"#))
}

/// 범례. items: (이름, 색, 값).
pub fn legend(items: &[(String, String, String)]) -> Raw {
    let inner: String = items
        .iter()
        .map(|(l, c, v)| {
            format!(
                r#"<span><i style="background:{c}"></i>{}{}</span>"#,
                esc(l),
                if v.is_empty() {
                    String::new()
                } else {
                    format!(" <b>{}</b>", esc(v))
                }
            )
        })
        .collect();
    Raw(format!(r#"<div class="legend">{inner}</div>"#))
}

/// 켜고 끄는 스위치. 바뀌면 `hx-post` 로 `checked=on`(켬) 또는 빈 값을 보낸다.
/// extra 에 hx-confirm 등 추가 속성을 넣을 수 있다.
pub fn toggle(on: impl Borrow<bool>, post_url: &str, extra: &str) -> Raw {
    let on = *on.borrow();
    Raw(format!(
        r#"<label class="switch"><input type="checkbox" name="on" {} hx-post="{}" hx-trigger="change" hx-swap="none" {extra}><span></span></label>"#,
        if on { "checked" } else { "" },
        esc(post_url),
    ))
}

/// MikroTik 로고(mikrotik.com/logo 도형). 색은 currentColor.
pub fn logo(class: &str) -> Raw {
    Raw(format!(
        r#"<svg class="{class}" viewBox="0 0 258.95 44.62" fill="currentColor" role="img" aria-label="MikroTik">{}{}</svg>"#,
        LOGO_TEXT, LOGO_SYMBOL
    ))
}

pub fn symbol(class: &str) -> Raw {
    Raw(format!(
        r#"<svg class="{class}" viewBox="0 0 41.83 44.62" fill="currentColor" role="img" aria-label="MikroTik">{LOGO_SYMBOL}</svg>"#
    ))
}

pub const LOGO_SYMBOL: &str = r#"<path d="M41.83,13.83c0-1.77-.96-3.4-2.5-4.26L23.3.62c-1.48-.83-3.28-.83-4.76,0L2.5,9.57c-1.54.86-2.5,2.49-2.5,4.26v17.08c0,1.78.97,3.42,2.53,4.28l16.04,8.82c1.46.81,3.24.81,4.7,0l16.04-8.82c1.56-.86,2.53-2.5,2.53-4.28V13.83ZM12.03,30.78c0,.4-.43.65-.78.46l-2.68-1.48c-.56-.31-.9-.89-.9-1.53v-8.07c0-.4.43-.65.78-.46l2.95,1.63c.39.21.63.62.63,1.07v8.38ZM34.16,28.19c0,.63-.34,1.22-.9,1.53l-2.68,1.48c-.35.19-.78-.06-.78-.46v-10.32c0-.4-.43-.65-.78-.46l-4.95,2.73c-.56.31-.9.89-.9,1.53v10.55c0,.32-.17.61-.45.76l-1.01.56c-.52.29-1.16.29-1.69,0l-.94-.52c-.28-.15-.45-.45-.45-.76v-10.66c0-.63-.34-1.22-.9-1.53l-9.81-5.42c-.17-.09-.27-.27-.27-.46v-.42c0-.63.34-1.22.9-1.53l1.4-.77c.52-.29,1.16-.29,1.69,0l8.48,4.69c.52.29,1.16.29,1.69,0l3.81-2.11c.36-.2.36-.72,0-.92l-8.51-4.7c-.36-.2-.36-.72,0-.92l2.9-1.6c.52-.29,1.16-.29,1.69,0l11.55,6.38c.56.31.9.89.9,1.53v11.81Z"/>"#;
const LOGO_TEXT: &str = r#"<path d="M160.74,13.41v2.5c0,.47-.38.84-.85.82-.71-.03-1.7-.06-2.3-.07-3.39,0-5.26,2.02-5.26,5.69v9.1c0,.45-.37.82-.82.82h-2.97c-.45,0-.82-.37-.82-.82V13.17c0-.45.37-.82.82-.82h2.83c.45,0,.82.37.82.82v1.16c1.35-1.4,3.52-2.16,6.19-2.16.44,0,1,.06,1.39.12.55.07.97.55.97,1.11ZM130.32,21.1c-.16-.21-.14-.5.04-.68l7.31-7.19c.33-.32.1-.88-.36-.88h-4.26c-.21,0-.4.08-.55.22l-8.24,7.56c-.33.3-.86.07-.86-.38v-6.58c0-.45-.37-.82-.82-.82h-2.97c-.45,0-.82.37-.82.82v18.27c0,.45.37.82.82.82h2.97c.46,0,.82-.37.82-.83l-.03-4.24c0-.23.09-.45.26-.61l2.56-2.38c.22-.2.56-.18.75.05l6.19,7.69c.16.19.39.31.64.31h4.27c.43,0,.67-.49.4-.83l-8.14-10.33ZM106.06,12.35h-2.97c-.45,0-.82.37-.82.82v18.27c0,.45.37.82.82.82h2.97c.45,0,.82-.37.82-.82V13.17c0-.45-.37-.82-.82-.82ZM212.57,12.35h-17.95c-.45,0-.82.37-.82.82v2.66c0,.45.37.82.82.82h6.1c.28,0,.51.23.51.51v14.28c0,.45.37.82.82.82h3.08c.45,0,.82-.37.82-.82v-14.28c0-.28.23-.51.51-.51h6.1c.45,0,.82-.37.82-.82v-2.66c0-.45-.37-.82-.82-.82ZM187.59,22.31c0,5.89-4.33,10.17-10.31,10.17s-10.34-4.28-10.34-10.17,4.35-10.13,10.34-10.13,10.31,4.26,10.31,10.13ZM182.94,22.31c0-3.55-2.27-5.94-5.66-5.94s-5.69,2.44-5.69,5.94,2.34,5.97,5.69,5.97,5.66-2.46,5.66-5.97ZM226.43,12.35h-2.97c-.45,0-.82.37-.82.82v18.27c0,.45.37.82.82.82h2.97c.45,0,.82-.37.82-.82V13.17c0-.45-.37-.82-.82-.82ZM82.08,12.18c-2.68,0-5.09.92-6.74,2.56-.22.22-.56.2-.76-.03-1.41-1.63-3.57-2.53-6.17-2.53-2.39,0-4.43.71-5.83,2.02v-1.02c0-.45-.37-.82-.82-.82h-2.83c-.45,0-.82.37-.82.82v18.27c0,.45.37.82.82.82h2.97c.45,0,.82-.37.82-.82v-9.41c0-3.55,1.82-5.59,4.99-5.59,2.79,0,4.21,1.63,4.21,4.85v10.15c0,.45.37.82.82.82h2.97c.45,0,.82-.37.82-.82v-9.41c0-3.55,1.82-5.59,4.99-5.59,2.8,0,4.21,1.63,4.21,4.85v10.15c0,.45.37.82.82.82h2.97c.45,0,.82-.37.82-.82v-10.54c0-5.54-3.01-8.72-8.26-8.72ZM258.84,31.43l-8.14-10.33c-.16-.21-.14-.5.04-.68l7.31-7.19c.33-.32.1-.88-.36-.88h-4.26c-.21,0-.4.08-.55.22l-8.24,7.56c-.33.3-.86.07-.86-.38v-6.58c0-.45-.37-.82-.82-.82h-2.97c-.45,0-.82.37-.82.82v18.27c0,.45.37.82.82.82h2.97c.46,0,.82-.37.82-.83l-.03-4.24c0-.23.09-.45.26-.61l2.56-2.38c.22-.2.56-.18.75.06l6.19,7.69c.16.19.39.31.64.31h4.27c.43,0,.67-.49.4-.83Z"/>"#;

/// 로그 한 줄(로그 화면·개요 "최근 경고"). compact 는 개요용 짧은 형태.
pub fn log_row(l: &crate::model::logs::Line, compact: impl Borrow<bool>) -> Raw {
    let compact = *compact.borrow();
    let lead = match (compact, l.icon) {
        (false, Some(ic)) => tile(ic, l.tone, "sm", &l.category).0,
        _ => dot_cls(l.tone, "mt-1.5").0,
    };
    let tone_cls = match l.tone {
        crate::model::Tone::Bad => "text-bad",
        crate::model::Tone::Warn => "text-warn",
        _ => "",
    };
    let count = if l.count > 1 {
        format!(
            r#"<span class="log-count">× {}{}</span>"#,
            l.count,
            l.first.as_ref().map(|f| format!(" · {}부터", esc(f))).unwrap_or_default()
        )
    } else {
        String::new()
    };
    let category = if compact {
        String::new()
    } else {
        format!(r#"<span class="log-cat">{}</span>"#, esc(&l.category))
    };
    let original = match (&l.original, compact) {
        (Some(o), false) => format!(r#"<span class="log-orig">{}</span>"#, esc(o)),
        _ => String::new(),
    };
    Raw(format!(
        r#"<div class="log-row">{lead}<span class="log-time{}">{}</span>{category}<span class="min-w-0 flex-1" title="{}"><span class="block {tone_cls}{}">{}{count}</span>{original}</span></div>"#,
        if compact { " compact" } else { "" },
        esc(&l.short_time(compact)),
        esc(l.original.as_deref().unwrap_or(&l.text)),
        if compact { " truncate" } else { " break-words" },
        esc(&l.text),
    ))
}
