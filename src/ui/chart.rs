//! 서버에서 그리는 SVG 차트. JS 차트 라이브러리 없이, 값이 바뀌면 htmx 로 조각째 다시 받는다.
//! 마우스를 올리면 각 시점의 값이 `<title>` 툴팁으로 보인다.

use super::{Raw, esc};

pub struct Series<'a> {
    pub label: &'a str,
    /// CSS 색(예: "var(--chart-1)").
    pub color: &'a str,
    pub values: Vec<f64>,
    /// 아래로 옅어지는 채움(영역 차트).
    pub fill: bool,
}

/// 보기 좋은 축 최댓값(1·2·5 × 10^n).
fn nice_max(v: f64) -> f64 {
    if v <= 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * p)
        .find(|m| *m >= v)
        .unwrap_or(10.0 * p)
}

/// 시계열 선·영역 차트. labels 는 각 시점의 툴팁 머리(시각 등), y_fmt 는 축·툴팁 값 표시.
/// id 는 같은 페이지에서 겹치지 않는 그라데이션 이름.
pub fn timeseries(
    id: &str,
    height: u32,
    labels: &[String],
    series: &[Series],
    y_fmt: &dyn Fn(f64) -> String,
    fixed_max: Option<f64>,
) -> Raw {
    const W: f64 = 600.0;
    let h = height as f64;
    let n = labels.len().max(series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    let max = fixed_max.unwrap_or_else(|| nice_max(series.iter().flat_map(|s| s.values.iter().copied()).fold(0.0, f64::max)));
    let x = |i: usize| if n <= 1 { W } else { i as f64 * W / (n - 1) as f64 };
    let y = |v: f64| h - (v / max).clamp(0.0, 1.0) * (h - 4.0);

    let mut defs = String::new();
    let mut paths = String::new();
    for (si, s) in series.iter().enumerate() {
        if s.values.is_empty() {
            continue;
        }
        let pts: Vec<String> = s
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| format!("{:.1},{:.1}", x(i + n - s.values.len()), y(*v)))
            .collect();
        let line = format!("M{}", pts.join("L"));
        if s.fill {
            let gid = format!("{id}-g{si}");
            defs.push_str(&format!(
                r#"<linearGradient id="{gid}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="{c}" stop-opacity="0.22"/><stop offset="1" stop-color="{c}" stop-opacity="0"/></linearGradient>"#,
                c = s.color
            ));
            let first = x(n - s.values.len());
            paths.push_str(&format!(
                r#"<path d="{line}L{W:.1},{h:.1}L{first:.1},{h:.1}Z" fill="url(#{gid})" stroke="none"/>"#
            ));
        }
        paths.push_str(&format!(
            r#"<path d="{line}" fill="none" stroke="{}" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round"/>"#,
            s.color
        ));
    }
    // 가로 눈금 4줄
    let mut grid = String::new();
    let mut axis = String::new();
    for k in 0..=3 {
        let v = max * k as f64 / 3.0;
        let gy = y(v);
        grid.push_str(&format!(
            r#"<line x1="0" x2="{W}" y1="{gy:.1}" y2="{gy:.1}" stroke="var(--border)" vector-effect="non-scaling-stroke"/>"#
        ));
        axis.push_str(&format!(r#"<span style="top:{:.1}%">{}</span>"#, gy / h * 100.0, esc(&y_fmt(v))));
    }
    // 시점별 툴팁 영역
    let mut hover = String::new();
    if n > 0 {
        // 각 시점의 영역은 이웃 시점과의 중간까지. 처음·끝은 그래프 끝까지 넓힌다.
        let edge = |i: usize| {
            if i == 0 {
                0.0
            } else if i >= n {
                W
            } else {
                (x(i - 1) + x(i)) / 2.0
            }
        };
        for i in 0..n {
            let mut tip = labels.get(i).cloned().unwrap_or_default();
            for s in series {
                let off = n - s.values.len();
                if i >= off {
                    tip.push_str(&format!("\n{} {}", s.label, y_fmt(s.values[i - off])));
                }
            }
            hover.push_str(&format!(
                r#"<rect x="{:.1}" y="0" width="{:.1}" height="{h}" fill="transparent"><title>{}</title></rect>"#,
                edge(i),
                edge(i + 1) - edge(i),
                esc(&tip)
            ));
        }
    }
    Raw(format!(
        r#"<div class="chart" style="height:{height}px"><div class="chart-axis">{axis}</div><svg viewBox="0 0 {W} {h}" preserveAspectRatio="none" role="img"><defs>{defs}</defs>{grid}{paths}{hover}</svg></div>"#
    ))
}

/// 시간대별 누적 막대. bins: (축 이름, 계열별 값), series: (이름, 색). label_every: 몇 칸마다 축 이름을 쓸지.
pub fn stacked_bars(height: u32, bins: &[(String, Vec<f64>)], series: &[(&str, &str)], unit: &str, label_every: usize) -> Raw {
    let h = height as f64;
    let max = nice_max(bins.iter().map(|(_, v)| v.iter().sum::<f64>()).fold(0.0, f64::max));
    let n = bins.len().max(1);
    let w = 100.0 / n as f64;
    let mut cols = String::new();
    let mut labels = String::new();
    for (i, (label, vals)) in bins.iter().enumerate() {
        let mut segs = String::new();
        let mut tip = label.clone();
        for (si, (name, color)) in series.iter().enumerate() {
            let v = vals.get(si).copied().unwrap_or(0.0);
            tip.push_str(&format!("\n{name} {v}{unit}"));
            if v > 0.0 {
                segs.push_str(&format!(r#"<div style="height:{:.2}%;background:{color}"></div>"#, v / max * 100.0));
            }
        }
        cols.push_str(&format!(r#"<div class="col" title="{}">{segs}</div>"#, esc(&tip)));
        if label_every > 0 && i % label_every == 0 {
            labels.push_str(&format!(r#"<span style="left:{:.2}%">{}</span>"#, (i as f64 + 0.5) * w, esc(label)));
        }
    }
    let mut axis = String::new();
    for k in 0..=2 {
        let v = max * k as f64 / 2.0;
        axis.push_str(&format!(r#"<span style="top:{:.1}%">{}</span>"#, 100.0 - v / max * 100.0, v as u64));
    }
    Raw(format!(
        r#"<div class="chart bars" style="height:{h}px"><div class="chart-axis">{axis}</div><div class="cols">{cols}</div><div class="chart-x">{labels}</div></div>"#
    ))
}

/// 항목별 가로 막대 목록(이름 · 막대 · 값). values 는 series 순서.
pub struct BarItem {
    pub label: String,
    pub sub: Option<String>,
    /// 이름 앞에 넣는 HTML(아이콘 등).
    pub lead: Option<Raw>,
    pub values: Vec<f64>,
}

pub fn bar_list(items: &[BarItem], series: &[(&str, &str)], fmt: &dyn Fn(f64) -> String, log: bool, empty: &str) -> Raw {
    if items.is_empty() {
        return Raw(format!(
            r#"<div class="py-6 text-center text-sm text-muted-foreground">{}</div>"#,
            esc(empty)
        ));
    }
    let max = items.iter().flat_map(|i| i.values.iter().copied()).fold(0.0, f64::max);
    let mut out = String::from(r#"<div class="barlist">"#);
    for it in items {
        let title: Vec<String> = series
            .iter()
            .enumerate()
            .map(|(i, (l, _))| format!("{l} {}", fmt(it.values.get(i).copied().unwrap_or(0.0))))
            .collect();
        let bars: String = series
            .iter()
            .enumerate()
            .map(|(i, (_, c))| super::c::bar(it.values.get(i).copied().unwrap_or(0.0), max, log, c, "").0)
            .collect();
        let nums: String = series
            .iter()
            .enumerate()
            .map(|(i, _)| {
                format!(
                    r#"<span class="{}">{}</span>"#,
                    if i > 0 { "text-muted-foreground" } else { "font-medium" },
                    esc(&fmt(it.values.get(i).copied().unwrap_or(0.0)))
                )
            })
            .collect();
        out.push_str(&format!(
            r#"<div class="barlist-row" title="{}"><div class="flex min-w-0 items-center gap-2">{}<div class="min-w-0"><div class="truncate text-[13px] font-medium">{}</div>{}</div></div><div class="grid gap-[3px]">{bars}</div><div class="barlist-num">{nums}</div></div>"#,
            esc(&title.join(" · ")),
            it.lead.as_ref().map(|r| r.0.as_str()).unwrap_or(""),
            esc(&it.label),
            it.sub.as_ref().map(|s| format!(r#"<div class="truncate text-[11px] text-muted-foreground">{}</div>"#, esc(s))).unwrap_or_default(),
        ));
    }
    out.push_str("</div>");
    Raw(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_maxes() {
        assert_eq!(nice_max(0.0), 1.0);
        assert_eq!(nice_max(7.0), 10.0);
        assert_eq!(nice_max(23.0), 25.0);
        assert_eq!(nice_max(1_200_000.0), 2_000_000.0);
    }

    #[test]
    fn renders_series() {
        let s = [Series {
            label: "다운로드",
            color: "var(--chart-1)",
            values: vec![1.0, 2.0, 3.0],
            fill: true,
        }];
        let out = timeseries("t", 200, &["a".into(), "b".into(), "c".into()], &s, &|v| format!("{v}"), None).0;
        assert!(out.contains("linearGradient") && out.contains("다운로드 3"));
    }
}
