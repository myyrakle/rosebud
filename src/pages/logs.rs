//! 로그: 전체/경고·오류, 검색, 분류 칩, 최근 24시간 막대그래프, 날짜별 묶음, 5초 자동 갱신.
//!
//! 막대그래프 시간대: 원본은 브라우저 시계로 "지금부터 24시간"을 나눴다. 서버는 브라우저 시간대를 모르고,
//! 라우터 로그 시각은 라우터 현지 시각(시간대 표시 없음)이다. 그래서 같은 현지 시각인 라우터 시계
//! (`system/clock` 의 date·time)를 기준으로 삼는다. 시계를 못 읽으면 가장 최근 로그 시각을 기준으로 한다.
//! 날짜 묶음의 "오늘/어제"도 같은 기준 날짜로 정한다.

use std::sync::Arc;

use askama::Template;
use axum::{
    Router,
    extract::Query,
    response::{IntoResponse, Response},
    routing::get,
};
use time::{Date, Duration, Month, PrimitiveDateTime, Time};

use crate::{
    AppState,
    model::{
        Row, RowExt, Tone,
        logs::{self, CATEGORIES, Line},
    },
    ui::{Ctx, Page, Raw, Shell, UiError, c, chart, render, urlenc},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/logs", get(page)).route("/logs/frag", get(frag))
}

/// 화면 상태(쿼리). cat 은 여러 번 올 수 있다.
struct Filter {
    warn: bool,
    q: String,
    cats: Vec<String>,
    auto: bool,
}

impl Filter {
    fn from(params: &[(String, String)]) -> Self {
        fn get<'a>(params: &'a [(String, String)], k: &'a str) -> impl Iterator<Item = &'a str> {
            params.iter().filter(move |(n, _)| n == k).map(|(_, v)| v.as_str())
        }
        let autos: Vec<&str> = get(params, "auto").collect();
        Filter {
            warn: get(params, "sev").last() == Some("warn"),
            q: get(params, "q").last().unwrap_or("").trim().to_string(),
            cats: get(params, "cat")
                .filter(|c| CATEGORIES.iter().any(|(k, _, _)| k == c))
                .map(str::to_string)
                .collect(),
            // 스위치는 꺼짐(auto=0)을 늘 보내고 켜지면 auto=1 을 더 보낸다. 쿼리가 없으면 켜짐.
            auto: autos.is_empty() || autos.contains(&"1"),
        }
    }

    fn query(&self) -> String {
        let mut q = format!("sev={}&q={}", if self.warn { "warn" } else { "all" }, urlenc(&self.q));
        for c in &self.cats {
            q.push_str(&format!("&cat={c}"));
        }
        q
    }

    fn keep(&self, l: &Row) -> bool {
        let topics = l.s("topics");
        if self.warn && logs::level(topics) == Tone::Idle {
            return false;
        }
        if !self.cats.is_empty() && !self.cats.iter().any(|c| logs::in_category(c, topics)) {
            return false;
        }
        if self.q.is_empty() {
            return true;
        }
        let msg = l.s("message");
        format!("{msg} {}", logs::translate(msg).unwrap_or_default())
            .to_lowercase()
            .contains(&self.q.to_lowercase())
    }
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn date(y: i32, m: u8, d: u8) -> Option<Date> {
    Date::from_calendar_date(y, Month::try_from(m).ok()?, d).ok()
}

fn mon(s: &str) -> Option<u8> {
    MONTHS.iter().position(|m| s.eq_ignore_ascii_case(m)).map(|i| i as u8 + 1)
}

/// 라우터 날짜: "2026-12-01"(7.10+) 또는 "dec/01/2026".
fn parse_date(s: &str) -> Option<Date> {
    let n = |x: &str| x.parse::<u8>().ok();
    if let [y, m, d] = s.split('-').collect::<Vec<_>>()[..] {
        return date(y.parse().ok()?, n(m)?, n(d)?);
    }
    if let [m, d, y] = s.split('/').collect::<Vec<_>>()[..] {
        return date(y.parse().ok()?, mon(m)?, n(d)?);
    }
    None
}

fn parse_clock(s: &str) -> Option<Time> {
    let mut it = s.split(':').map(|x| x.get(..2).unwrap_or(x).parse::<u8>().ok());
    Time::from_hms(it.next()??, it.next()??, it.next().flatten().unwrap_or(0)).ok()
}

/// 로그 시각을 기준 날짜(today)에 맞춰 푼다. RouterOS 는 버전·날짜에 따라
/// "2026-12-01 13:40:05", "12-01 13:40:05", "dec/01 13:40:05", "13:40:05"(오늘) 처럼 준다.
fn parse_log_time(s: &str, today: Date) -> Option<PrimitiveDateTime> {
    let (d, t) = match s.split_once(' ') {
        Some((d, t)) => (Some(d), t),
        None => (None, s),
    };
    let time = parse_clock(t)?;
    let day = match d {
        None => today,
        Some(d) => parse_date(d).or_else(|| {
            let n = |x: &str| x.parse::<u8>().ok();
            let (m, dd) = match (d.split_once('-'), d.split_once('/')) {
                (Some((m, dd)), _) => (n(m)?, n(dd)?),
                (_, Some((m, dd))) => (mon(m)?, n(dd)?),
                _ => return None,
            };
            // 연도가 없으면 기준 연도, 기준보다 뒤면 작년.
            let this = date(today.year(), m, dd)?;
            if this > today { date(today.year() - 1, m, dd) } else { Some(this) }
        })?,
    };
    Some(PrimitiveDateTime::new(day, time))
}

#[cfg(test)]
fn ymd(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day())
}

fn day_label(d: Date, today: Date) -> String {
    if d == today {
        "오늘".into()
    } else if Some(d) == today.previous_day() {
        "어제".into()
    } else {
        format!("{}월 {}일", d.month() as u8, d.day())
    }
}

const SEV: [(&str, &str); 3] = [("정보", "var(--chart-neutral)"), ("경고", "var(--warn)"), ("오류", "var(--bad)")];

/// 최근 24시간(기준 시각이 든 시간대까지) 1시간 막대. 값은 (정보, 경고, 오류).
fn histogram(rows: &[Row], now: PrimitiveDateTime, today: Date) -> (Raw, Raw) {
    let hour = now.replace_minute(0).and_then(|t| t.replace_second(0)).unwrap_or(now);
    let start = hour - Duration::hours(23);
    let mut bins: Vec<(String, Vec<f64>)> = (0..24)
        .map(|i| (format!("{:02}시", (start + Duration::hours(i)).hour()), vec![0.0; 3]))
        .collect();
    for l in rows {
        let Some(t) = parse_log_time(l.s("time"), today) else { continue };
        let secs = (t - start).whole_seconds();
        if secs < 0 {
            continue;
        }
        let Some(bin) = bins.get_mut((secs / 3600) as usize) else {
            continue;
        };
        let k = match logs::level(l.s("topics")) {
            Tone::Bad => 2,
            Tone::Warn => 1,
            _ => 0,
        };
        bin.1[k] += 1.0;
    }
    let totals: Vec<(String, String, String)> = SEV
        .iter()
        .enumerate()
        .map(|(i, (l, col))| {
            let n: f64 = bins.iter().map(|b| b.1[i]).sum();
            (l.to_string(), col.to_string(), format!("{n}"))
        })
        .collect();
    (chart::stacked_bars(150, &bins, &SEV, "건", 3), c::legend(&totals))
}

struct Day {
    label: String,
    count: usize,
    lines: Vec<Line>,
}

#[derive(Template)]
#[template(path = "pages/logs_body.html")]
struct Body {
    auto: bool,
    frag_url: String,
    chart: Raw,
    legend: Raw,
    days: Vec<Day>,
    count: usize,
    warn_count: usize,
    /// 자동 갱신 조각이면 머리의 건수도 함께 바꾼다(hx-swap-oob).
    oob: bool,
}

struct Chip {
    key: &'static str,
    label: &'static str,
    icon: &'static str,
    on: bool,
}

#[derive(Template)]
#[template(path = "pages/logs.html")]
struct View {
    shell: Shell,
    f: Filter,
    chips: Vec<Chip>,
    body: Raw,
    count: usize,
    warn_count: usize,
}

/// 기준 시각: 라우터 시계, 못 읽으면 가장 최근 로그, 그것도 없으면 서버 UTC.
fn reference(clock: Option<&Row>, rows: &[Row]) -> PrimitiveDateTime {
    let utc = time::OffsetDateTime::now_utc();
    let utc = PrimitiveDateTime::new(utc.date(), utc.time());
    if let Some(c) = clock
        && let (Some(d), Some(t)) = (parse_date(c.s("date")), parse_clock(c.s("time")))
    {
        return PrimitiveDateTime::new(d, t);
    }
    rows.iter()
        .rev()
        .find_map(|l| parse_log_time(l.s("time"), utc.date()))
        .unwrap_or(utc)
}

async fn build(ctx: &Ctx, f: &Filter, oob: bool) -> Result<(Body, usize), UiError> {
    let (rows, clock) = tokio::join!(ctx.list("log"), ctx.one("system/clock"));
    let rows = rows?;
    let now = reference(clock.as_ref().ok(), &rows);
    let today = now.date();
    let (chart, legend) = histogram(&rows, now, today);
    let warn_count = rows.iter().filter(|l| logs::level(l.s("topics")) != Tone::Idle).count();

    let mut shown: Vec<Row> = rows.iter().filter(|l| f.keep(l)).cloned().collect();
    shown.reverse();
    let count = shown.len();
    // 이어지는 같은 날짜끼리 묶는다(날짜가 없으면 오늘).
    let mut groups: Vec<(Date, Vec<Row>)> = Vec::new();
    for l in shown {
        let d = parse_log_time(l.s("time"), today).map(|t| t.date()).unwrap_or(today);
        match groups.last_mut() {
            Some((gd, list)) if *gd == d => list.push(l),
            _ => groups.push((d, vec![l])),
        }
    }
    let days = groups
        .into_iter()
        .map(|(d, list)| {
            let lines = logs::group(&list);
            Day {
                label: day_label(d, today),
                count: lines.iter().map(|l| l.count).sum(),
                lines,
            }
        })
        .collect();
    Ok((
        Body {
            auto: f.auto,
            frag_url: format!("/logs/frag?{}", f.query()),
            chart,
            legend,
            days,
            count,
            warn_count,
            oob,
        },
        warn_count,
    ))
}

async fn page(ctx: Ctx, Query(params): Query<Vec<(String, String)>>) -> Page {
    let f = Filter::from(&params);
    let (shell, built) = tokio::join!(ctx.shell("/logs"), build(&ctx, &f, false));
    let (body, warn_count) = built?;
    let count = body.count;
    let chips = CATEGORIES
        .iter()
        .map(|(key, label, icon)| Chip {
            key,
            label,
            icon,
            on: f.cats.iter().any(|c| c == key),
        })
        .collect();
    Ok(render(View {
        shell,
        chips,
        body: Raw(body.render().map_err(|e| UiError(e.to_string()))?),
        count,
        warn_count,
        f,
    }))
}

async fn frag(ctx: Ctx, Query(params): Query<Vec<(String, String)>>) -> Response {
    let f = Filter::from(&params);
    match build(&ctx, &f, true).await {
        Ok((body, _)) => render(body),
        Err(e) => e.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_router_times() {
        let today = date(2026, 12, 1).unwrap();
        let t = |s: &str| parse_log_time(s, today).map(|x| format!("{} {:02}:{:02}", ymd(x.date()), x.hour(), x.minute()));
        assert_eq!(t("2026-11-30 12:55:03").as_deref(), Some("2026-11-30 12:55"));
        assert_eq!(t("13:40:05").as_deref(), Some("2026-12-01 13:40"));
        assert_eq!(t("11-30 08:01:00").as_deref(), Some("2026-11-30 08:01"));
        assert_eq!(t("dec/25 08:01:00").as_deref(), Some("2025-12-25 08:01"));
        assert_eq!(parse_date("dec/01/2026"), Some(today));
        assert_eq!(day_label(date(2026, 11, 30).unwrap(), today), "어제");
        assert_eq!(day_label(date(2026, 11, 2).unwrap(), today), "11월 2일");
    }

    #[test]
    fn buckets_by_router_hour() {
        let row = |t: &str, topics: &str| {
            serde_json::json!({ "time": t, "topics": topics, "message": "x" })
                .as_object()
                .unwrap()
                .clone()
        };
        let today = date(2026, 12, 1).unwrap();
        let now = PrimitiveDateTime::new(today, Time::from_hms(13, 42, 0).unwrap());
        let rows = vec![
            row("2026-11-30 13:59:59", "system,info"), // 범위 밖(24시간 전)
            row("2026-11-30 14:00:00", "system,info"), // 첫 칸
            row("13:10:00", "system,error,critical"),  // 마지막 칸
            row("2026-12-01 13:41:00", "dns,warning"), // 마지막 칸
        ];
        let (bars, legend) = histogram(&rows, now, today);
        assert!(bars.0.contains("14시\n정보 1건"));
        assert!(bars.0.contains("13시\n정보 0건\n경고 1건\n오류 1건"));
        assert!(legend.0.contains("정보 <b>1</b>"));
    }
}
