//! 인터넷 회선: 장애 전환 순위(경로 distance)와 켜고 끄기, 회선별 실시간 속도.
//! 목록은 10초마다(#wan-body), 속도는 2초마다(/wan/rates 가 OOB 로 회선별 칸만) 다시 받는다.

use std::{collections::BTreeMap, collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::{Path, Query},
    http::{Method, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;

use crate::{
    AppState,
    model::{Row, RowExt, Tone, wan},
    ui::{self, Ctx, Page, Raw, Shell, UiError, esc, fmt, form::flag, render},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/wan", get(page))
        .route("/wan/list", get(list_frag))
        .route("/wan/rates", get(rates_frag))
        .route("/wan/move", post(move_line))
        .route("/wan/top", post(top))
        .route("/wan/toggle/{id}", post(toggle))
}

/// 회선 한 줄의 속도 칸(↓·↑ 값과 막대). 2초마다 OOB 로 바뀐다.
struct Rate {
    name: String,
    down: String,
    up: String,
    down_bar: Raw,
    up_bar: Raw,
}

impl Rate {
    fn dom_id(&self) -> String {
        dom_id(&self.name)
    }
}

fn dom_id(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("wan-rate-{safe}")
}

struct Line {
    w: wan::Wan,
    rank: usize,
    first: bool,
    last: bool,
    rate: Rate,
}

impl Line {
    /// 배지 색: 사용 중은 초록, 정상 대기는 회색, 나머지는 상태 색.
    fn badge_tone(&self) -> &'static str {
        if self.w.active {
            "ok"
        } else if self.w.tone == Tone::Ok {
            "idle"
        } else {
            self.w.tone.class()
        }
    }
    fn vals(&self) -> String {
        json!({ "id": self.w.route_id }).to_string()
    }
    fn up_vals(&self) -> String {
        json!({ "id": self.w.route_id, "dir": "-1" }).to_string()
    }
    fn down_vals(&self) -> String {
        json!({ "id": self.w.route_id, "dir": "1" }).to_string()
    }
    fn top_title(&self) -> String {
        format!("{}을(를) 1순위로", self.w.name)
    }
    /// 켜고 끄는 스위치. 지금 쓰는 회선을 끌 때만 확인 창을 띄운다.
    fn switch(&self) -> Raw {
        let extra = if self.w.active && !self.w.disabled {
            format!(
                r#"hx-confirm="{}" data-confirm-message="지금 사용 중인 회선입니다. 다음 순위로 넘어가는 동안 연결이 잠깐 끊깁니다." data-confirm-ok="끄기" data-danger aria-label="{}""#,
                esc(&format!("{} 끄기", self.w.name)),
                esc(&format!("{} 사용", self.w.name)),
            )
        } else {
            format!(r#"aria-label="{}""#, esc(&format!("{} 사용", self.w.name)))
        };
        ui::c::toggle(!self.w.disabled, &format!("/wan/toggle/{}", ui::urlenc(&self.w.route_id)), &extra)
    }
}

#[derive(Template)]
#[template(path = "pages/wan_body.html")]
struct Body {
    lines: Vec<Line>,
    healthy: usize,
    total: usize,
    names: String,
}

#[derive(Template)]
#[template(path = "pages/wan_rates.html")]
struct Rates {
    rates: Vec<Rate>,
}

#[derive(Template)]
#[template(path = "pages/wan.html")]
struct View {
    shell: Shell,
    body: Raw,
}

async fn wans(ctx: &Ctx) -> Result<Vec<wan::Wan>, UiError> {
    let [a, b, c, d, e] = wan::SOURCES;
    let (routes, ifaces, addrs, mangle, dhcpc) = tokio::try_join!(ctx.list(a), ctx.list(b), ctx.list(c), ctx.list(d), ctx.list(e))?;
    Ok(wan::build(&routes, &ifaces, &addrs, &mangle, &dhcpc))
}

/// monitor-traffic 한 번. 실패하면 빈 결과(속도 칸은 "—").
async fn monitor(ctx: &Ctx, names: &[String]) -> BTreeMap<String, Row> {
    if names.is_empty() {
        return BTreeMap::new();
    }
    let r = ctx
        .cmd("interface/monitor-traffic", json!({ "interface": names.join(","), "once": "" }))
        .await;
    crate::model::rows(r.unwrap_or_default())
        .into_iter()
        .map(|m| (m.s("name").to_string(), m))
        .collect()
}

fn rates_of(names: &[String], mt: &BTreeMap<String, Row>) -> Vec<Rate> {
    let max = mt
        .values()
        .flat_map(|r| [r.num("rx-bits-per-second"), r.num("tx-bits-per-second")])
        .fold(1e6, f64::max);
    names
        .iter()
        .map(|n| {
            let m = mt.get(n);
            let rx = m.map(|r| r.num("rx-bits-per-second")).unwrap_or(0.0);
            let tx = m.map(|r| r.num("tx-bits-per-second")).unwrap_or(0.0);
            Rate {
                name: n.clone(),
                down: m.map(|_| fmt::bits_str(rx)).unwrap_or_else(|| "—".into()),
                up: m.map(|_| fmt::bits_str(tx)).unwrap_or_else(|| "—".into()),
                down_bar: ui::c::bar(rx, max, false, "var(--chart-1)", ""),
                up_bar: ui::c::bar(tx, max, false, "var(--chart-2)", ""),
            }
        })
        .collect()
}

async fn body(ctx: &Ctx) -> Result<String, UiError> {
    let list = wans(ctx).await?;
    let names: Vec<String> = list.iter().map(|w| w.name.clone()).collect();
    let mt = monitor(ctx, &names).await;
    let n = list.len();
    let healthy = list.iter().filter(|w| w.tone == Tone::Ok).count();
    let lines = list
        .into_iter()
        .zip(rates_of(&names, &mt))
        .enumerate()
        .map(|(i, (w, rate))| Line {
            w,
            rank: i + 1,
            first: i == 0,
            last: i + 1 == n,
            rate,
        })
        .collect();
    Body {
        lines,
        healthy,
        total: n,
        names: ui::urlenc(&names.join(",")),
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

async fn page(ctx: Ctx) -> Page {
    let (shell, body) = tokio::join!(ctx.shell("/wan"), body(&ctx));
    Ok(render(View { shell, body: Raw(body?) }))
}

fn html(s: String) -> Response {
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], s).into_response()
}

async fn list_frag(ctx: Ctx) -> Result<Response, UiError> {
    Ok(html(body(&ctx).await?))
}

#[derive(serde::Deserialize)]
struct NamesQ {
    #[serde(default)]
    names: String,
}

/// 속도 칸만 OOB 로. 목록 조각이 회선 이름을 쿼리로 넘겨 회선 목록을 다시 읽지 않는다.
async fn rates_frag(ctx: Ctx, Query(q): Query<NamesQ>) -> Result<Response, UiError> {
    let names: Vec<String> = q.names.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
    let mt = monitor(&ctx, &names).await;
    Rates {
        rates: rates_of(&names, &mt),
    }
    .render()
    .map(html)
    .map_err(|e| UiError(e.to_string()))
}

/// 회선 순서를 바꾼다. 지금 쓰는 distance 값들을 작은 것부터 새 순서에 다시 나눠 준다.
async fn reorder(ctx: &Ctx, list: &[wan::Wan], order: &[&wan::Wan], label: &str) -> Response {
    let mut slots: Vec<i64> = list.iter().map(|w| w.distance).collect();
    slots.sort();
    for (w, slot) in order.iter().zip(slots) {
        if w.distance != slot {
            let path = format!("ip/route/{}", w.route_id);
            let step = format!("{} 우선순위 {slot}", w.name);
            if let Err(e) = ctx
                .change(Method::PATCH, &path, Some(json!({ "distance": slot.to_string() })), &step)
                .await
            {
                return ui::failed(&step, e);
            }
        }
    }
    // 원본처럼 단계별 알림 없이 "<label> 완료" 하나만(여러 건이라 되돌리기 버튼은 없다).
    ui::changed(label, None)
}

async fn move_line(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let list = match wans(&ctx).await {
        Ok(l) => l,
        Err(e) => return ui::failed("순위 변경", e),
    };
    let id = ui::form::val(&form, "id");
    let dir: i64 = ui::form::val(&form, "dir").parse().unwrap_or(0);
    let Some(i) = list.iter().position(|w| w.route_id == id) else {
        return ui::failed("순위 변경", UiError("회선을 찾을 수 없습니다.".into()));
    };
    let j = i as i64 + dir;
    if dir == 0 || j < 0 || j >= list.len() as i64 {
        return ui::toast("bad", "순위 변경 실패", Some("더 옮길 수 없습니다."));
    }
    let mut order: Vec<&wan::Wan> = list.iter().collect();
    order.swap(i, j as usize);
    let label = format!("{} 순위 변경", list[i].name);
    reorder(&ctx, &list, &order, &label).await
}

async fn top(ctx: Ctx, Form(form): Form<HashMap<String, String>>) -> Response {
    let list = match wans(&ctx).await {
        Ok(l) => l,
        Err(e) => return ui::failed("1순위 변경", e),
    };
    let id = ui::form::val(&form, "id");
    let Some(i) = list.iter().position(|w| w.route_id == id) else {
        return ui::failed("1순위 변경", UiError("회선을 찾을 수 없습니다.".into()));
    };
    let mut order: Vec<&wan::Wan> = vec![&list[i]];
    order.extend(list.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, w)| w));
    let label = format!("{} 1순위 변경", list[i].name);
    reorder(&ctx, &list, &order, &label).await
}

async fn toggle(ctx: Ctx, Path(id): Path<String>, Form(form): Form<HashMap<String, String>>) -> Response {
    let on = flag(&form, "on");
    let name = wans(&ctx)
        .await
        .ok()
        .and_then(|l| l.into_iter().find(|w| w.route_id == id).map(|w| w.name))
        .unwrap_or_else(|| id.clone());
    let label = format!("{name} {}", if on { "켜기" } else { "끄기" });
    let body = json!({ "disabled": if on { "false" } else { "true" } });
    ui::done(
        &label,
        ctx.change(Method::PATCH, &format!("ip/route/{id}"), Some(body), &label).await,
    )
}
