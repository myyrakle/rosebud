//! 시스템: 장비 정보·이름, DNS, 장비 부하 그래프, 관리 서비스, 사용자 비밀번호, 백업·설정 내보내기, 재부팅.
//! 부하 그래프는 3초, 백업 목록은 10초마다 조각만 다시 받는다.

use std::{collections::HashMap, sync::Arc};

use askama::Template;
use axum::{
    Form, Router,
    extract::Query,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;

use crate::{
    AppState,
    model::{Row, RowExt},
    session::Sample,
    ui::{
        self, COOKIE, Ctx, Page, Raw, Shell, UiError, chart, fmt,
        form::{Field, FormDialog, flag, val},
        render,
    },
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/system", get(page))
        .route("/system/load", get(load_frag))
        .route("/system/backups", get(backups_frag))
        .route("/system/dialog/rename", get(rename_dialog))
        .route("/system/rename", post(rename))
        .route("/system/dialog/dns", get(dns_dialog))
        .route("/system/dns", post(dns))
        .route("/system/service/toggle", post(service_toggle))
        .route("/system/dialog/service-addr", get(service_addr_dialog))
        .route("/system/service/addr", post(service_addr))
        .route("/system/dialog/password", get(password_dialog))
        .route("/system/password", post(password))
        .route("/system/export", post(export))
        .route("/system/backup", post(backup))
        .route("/system/reboot", post(reboot))
}

fn svc_hint(name: &str) -> &'static str {
    match name {
        "ftp" => "파일 주고받기",
        "ssh" => "명령어 터미널 접속",
        "telnet" => "암호화 없는 터미널 접속",
        "www" => "웹 관리 화면과 REST API",
        "www-ssl" => "암호화된 웹 관리",
        "winbox" => "MikroTik 전용 관리 프로그램",
        "api" => "프로그램 연동용",
        "api-ssl" => "프로그램 연동용 (암호화)",
        _ => "",
    }
}

fn svc_label(name: &str) -> String {
    match name {
        "ftp" => "FTP",
        "ssh" => "SSH",
        "telnet" => "Telnet",
        "www" => "웹 (이 화면이 씀)",
        "www-ssl" => "웹 HTTPS",
        "winbox" => "WinBox",
        "api" => "API",
        "api-ssl" => "API SSL",
        other => other,
    }
    .to_string()
}

fn group_label(g: &str) -> String {
    match g {
        "full" => "전체 권한",
        "write" => "설정 변경",
        "read" => "보기만",
        other => other,
    }
    .to_string()
}

/// 관리 서비스 한 줄.
struct Service {
    id: String,
    name: String,
    label: String,
    hint: &'static str,
    port: String,
    address: String,
    on: bool,
    /// 켜져 있는 telnet·ftp.
    insecure: bool,
}

impl Service {
    fn from(s: &Row) -> Self {
        let on = !s.truthy("disabled");
        Service {
            id: s.id().to_string(),
            name: s.s("name").to_string(),
            label: svc_label(s.s("name")),
            hint: svc_hint(s.s("name")),
            port: s.s("port").to_string(),
            address: s.s("address").to_string(),
            on,
            insecure: on && ["telnet", "ftp"].contains(&s.s("name")),
        }
    }
    fn toggle_url(&self) -> String {
        format!("/system/service/toggle?id={}", ui::urlenc(&self.id))
    }
    /// 스위치 접근성 이름(화면 읽기 프로그램용).
    fn toggle_aria(&self) -> String {
        format!(r#"aria-label="{} 사용""#, ui::esc(&self.name))
    }
    fn addr_url(&self) -> String {
        format!("/system/dialog/service-addr?id={}", ui::urlenc(&self.id))
    }
    /// 켜진 www 를 끌 때만 확인을 받는다(이 화면이 멈춘다).
    fn guarded(&self) -> bool {
        self.on && self.name == "www"
    }
}

struct User {
    name: String,
    group: String,
    last: String,
    address: String,
    pw_url: String,
}

struct BackupFile {
    name: String,
    size: String,
    time: String,
}

#[derive(Template)]
#[template(path = "pages/system_load.html")]
struct Load {
    cpu: String,
    mem: String,
    chart: Raw,
}

#[derive(Template)]
#[template(path = "pages/system_backups.html")]
struct Backups {
    files: Vec<BackupFile>,
}

#[derive(Template)]
#[template(path = "pages/system.html")]
struct View {
    shell: Shell,
    /// (항목, 값 HTML)
    device: Vec<(&'static str, Raw)>,
    dns: Vec<(&'static str, Raw)>,
    load: Raw,
    services: Vec<Service>,
    users: Vec<User>,
    backups: Raw,
}

fn mono(s: &str) -> Raw {
    Raw(format!(r#"<span class="font-mono">{}</span>"#, ui::esc(s)))
}

fn text(s: &str) -> Raw {
    Raw(ui::esc(s))
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() { "—" } else { s }
}

fn frag_html(r: Result<String, UiError>) -> Response {
    match r {
        Ok(html) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response(),
        Err(e) => e.into_response(),
    }
}

/// 유닉스 초 → "HH:MM:SS UTC".
fn clock(t: i64) -> String {
    let d = time::OffsetDateTime::from_unix_timestamp(t).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!("{:02}:{:02}:{:02} UTC", d.hour(), d.minute(), d.second())
}

/// 메모리 사용률(%).
fn mem_pct(r: &Row) -> f64 {
    fmt::pct(r.num("total-memory") - r.num("free-memory"), r.num("total-memory")) as f64
}

/// 장비 부하: 이 화면을 연 동안 쌓은 CPU·메모리 표본.
async fn load(ctx: &Ctx, res: Option<&Row>) -> Result<String, UiError> {
    let fetched;
    let res = match res {
        Some(r) => Some(r),
        None => {
            fetched = ctx.one("system/resource").await.ok();
            fetched.as_ref()
        }
    };
    let samples = match res {
        Some(r) => ctx.state.sessions.push_sample(
            &ctx.sid,
            "system",
            Sample {
                t: time::OffsetDateTime::now_utc().unix_timestamp(),
                a: r.num("cpu-load"),
                b: mem_pct(r),
            },
            3,
        ),
        // 한 번 못 읽으면 다음 갱신에서 다시(원본도 건너뛴다).
        None => ctx.state.sessions.samples(&ctx.sid, "system"),
    };
    // 표본이 하나뿐이면 선이 점이 되어 안 보이므로 같은 값을 하나 더 둔다.
    let mut samples = samples;
    if samples.len() == 1 {
        samples.insert(0, samples[0]);
    }
    let labels: Vec<String> = samples.iter().map(|s| clock(s.t)).collect();
    let series = [
        chart::Series {
            label: "CPU",
            color: "var(--chart-1)",
            values: samples.iter().map(|s| s.a).collect(),
            fill: false,
        },
        chart::Series {
            label: "메모리",
            color: "var(--chart-2)",
            values: samples.iter().map(|s| s.b).collect(),
            fill: false,
        },
    ];
    let last = samples.last();
    Load {
        cpu: last.map(|s| format!("{}%", s.a)).unwrap_or_else(|| "—".into()),
        mem: last.map(|s| format!("{}%", s.b)).unwrap_or_else(|| "—".into()),
        chart: chart::timeseries("sys-load", 160, &labels, &series, &|v| format!("{v:.0}%"), Some(100.0)),
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

/// 파일 시각: 수정 시각, 없으면 만든 시각. 정렬과 표시에 같이 쓴다.
fn file_time(f: &Row) -> &str {
    [f.s("last-modified"), f.s("creation-time")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("")
}

/// 라우터에 저장된 백업(.backup)·내보낸 설정(.rsc), 최근 것부터.
async fn backups(ctx: &Ctx) -> Result<String, UiError> {
    let mut files: Vec<Row> = ctx
        .list("file")
        .await?
        .into_iter()
        .filter(|f| f.s("name").ends_with(".backup") || f.s("name").ends_with(".rsc"))
        .collect();
    files.sort_by(|a, b| file_time(b).cmp(file_time(a)));
    Backups {
        files: files
            .iter()
            .map(|f| BackupFile {
                name: f.s("name").to_string(),
                size: fmt::bytes(f.num("size")),
                time: file_time(f).to_string(),
            })
            .collect(),
    }
    .render()
    .map_err(|e| UiError(e.to_string()))
}

async fn page(ctx: Ctx) -> Page {
    let (shell, base, rb, clock) = tokio::join!(
        ctx.shell("/system"),
        async {
            tokio::try_join!(
                ctx.one("system/resource"),
                ctx.one("system/identity"),
                ctx.one("ip/dns"),
                ctx.list("ip/service"),
                ctx.list("user")
            )
        },
        ctx.one("system/routerboard"),
        ctx.one("system/clock"),
    );
    let (r, identity, dns, services, users) = base?;
    // 펌웨어·시계는 없어도(가상 라우터 등) 화면을 그린다.
    let rb = rb.unwrap_or_default();
    let clock = clock.unwrap_or_default();
    let (load, backups) = tokio::join!(load(&ctx, Some(&r)), backups(&ctx));

    let cur = rb.s("current-firmware");
    let up = rb.s("upgrade-firmware");
    let mut firmware = ui::esc(or_dash(cur));
    if !up.is_empty() && up != cur {
        firmware.push_str(&format!(
            r#"<span class="sys-badge">{}</span>"#,
            crate::ui::c::badge("warn", &format!("{up} 적용 대기"))
        ));
    }
    let time = format!(
        r#"{} {} <span class="text-muted-foreground">{}</span>"#,
        ui::esc(clock.s("date")),
        ui::esc(clock.s("time")),
        ui::esc(clock.s("time-zone-name"))
    );
    let name = identity.s("name").to_string();
    let device = vec![
        ("이름", Raw(format!("<b>{}</b>", ui::esc(&name)))),
        ("모델", text(r.s("board-name"))),
        ("RouterOS", text(r.s("version"))),
        ("펌웨어", Raw(firmware)),
        ("시리얼", mono(or_dash(rb.s("serial-number")))),
        ("시간", Raw(time)),
        ("가동", text(&fmt::human_duration(fmt::parse_duration(r.s("uptime"))))),
    ];
    let none_or = |s: &str| if s.is_empty() { "없음".to_string() } else { s.to_string() };
    let dns_rows = vec![
        ("직접 지정", mono(&none_or(dns.s("servers")))),
        ("통신사 제공", mono(&none_or(dns.s("dynamic-servers")))),
        (
            "내부 기기 DNS 응답",
            text(if dns.truthy("allow-remote-requests") { "켜짐" } else { "꺼짐" }),
        ),
        ("캐시", text(&format!("{} / {} KiB", dns.s("cache-used"), dns.s("cache-size")))),
    ];
    Ok(render(View {
        shell,
        device,
        dns: dns_rows,
        load: Raw(load?),
        services: services.iter().filter(|s| !s.truthy("dynamic")).map(Service::from).collect(),
        users: users
            .iter()
            .map(|u| User {
                name: u.s("name").to_string(),
                group: group_label(u.s("group")),
                last: or_dash(u.s("last-logged-in")).to_string(),
                address: u.s("address").to_string(),
                pw_url: format!("/system/dialog/password?id={}", ui::urlenc(u.id())),
            })
            .collect(),
        // 파일 목록을 못 읽어도 나머지 화면은 그린다.
        backups: Raw(backups.unwrap_or_else(|e| {
            format!(
                r#"<div id="sys-backups" class="card py-0" hx-get="/system/backups" hx-trigger="every 10s" hx-swap="outerHTML"><div class="empty">백업 목록을 불러오지 못했습니다: {}</div></div>"#,
                ui::esc(&e.0)
            )
        })),
    }))
}

async fn load_frag(ctx: Ctx) -> Response {
    frag_html(load(&ctx, None).await)
}

async fn backups_frag(ctx: Ctx) -> Response {
    frag_html(backups(&ctx).await)
}

type F = Form<HashMap<String, String>>;
type Q = Query<HashMap<String, String>>;

// ---------- 장비 이름 ----------

async fn rename_dialog(ctx: Ctx) -> Page {
    let id = ctx.one("system/identity").await?;
    Ok(FormDialog::new("장비 이름", "/system/rename")
        .field(Field::text("name", "이름", id.s("name")).required())
        .into_response())
}

async fn rename(ctx: Ctx, Form(f): F) -> Response {
    let label = "장비 이름 변경";
    let r = ctx
        .change(Method::POST, "system/identity/set", Some(json!({ "name": val(&f, "name") })), label)
        .await;
    ui::done(label, r)
}

// ---------- DNS ----------

async fn dns_dialog(ctx: Ctx) -> Page {
    let d = ctx.one("ip/dns").await?;
    Ok(FormDialog::new("DNS", "/system/dns")
        .field(
            Field::text("servers", "직접 지정 서버", d.s("servers"))
                .placeholder("1.1.1.1,8.8.8.8")
                .mono(),
        )
        .field(Field::toggle("remote", "내부 기기 DNS 응답", d.truthy("allow-remote-requests")))
        .into_response())
}

async fn dns(ctx: Ctx, Form(f): F) -> Response {
    let label = "DNS 설정 변경";
    let body = json!({
        "servers": val(&f, "servers"),
        "allow-remote-requests": if flag(&f, "remote") { "yes" } else { "no" },
    });
    ui::done(label, ctx.change(Method::POST, "ip/dns/set", Some(body), label).await)
}

// ---------- 관리 서비스 ----------

async fn service(ctx: &Ctx, id: &str) -> Result<Row, UiError> {
    if !ui::valid_id(id) {
        return Err(UiError("잘못된 서비스 id".into()));
    }
    ctx.one(&format!("ip/service/{id}")).await
}

async fn service_toggle(ctx: Ctx, Query(q): Q, Form(f): F) -> Response {
    let id = val(&q, "id");
    let on = flag(&f, "on");
    let s = match service(&ctx, &id).await {
        Ok(s) => s,
        Err(e) => return ui::failed("서비스 변경", e),
    };
    let label = format!("{} {}", s.s("name"), if on { "켜기" } else { "끄기" });
    let body = json!({ "disabled": if on { "false" } else { "true" } });
    ui::done(
        &label,
        ctx.change(Method::PATCH, &format!("ip/service/{id}"), Some(body), &label).await,
    )
}

async fn service_addr_dialog(ctx: Ctx, Query(q): Q) -> Page {
    let id = val(&q, "id");
    let s = service(&ctx, &id).await?;
    let title = format!("{} 접속 허용 주소", svc_label(s.s("name")));
    Ok(FormDialog::new(&title, &format!("/system/service/addr?id={}", ui::urlenc(&id)))
        .field(
            Field::text("address", "허용할 주소·대역 (쉼표로 구분, 비우면 제한 없음)", s.s("address"))
                .placeholder("192.168.88.0/24,10.101.0.0/24")
                .mono(),
        )
        .into_response())
}

/// www 에 접근 제한을 걸기 전 한 번 더 묻는 창. 입력 창 자리(#modal)를 바꿔 넣는다.
#[derive(Template)]
#[template(path = "pages/system_confirm.html")]
struct Confirm {
    title: String,
    message: String,
    ok: String,
    action: String,
    address: String,
}

async fn service_addr(ctx: Ctx, Query(q): Q, Form(f): F) -> Response {
    let id = val(&q, "id");
    let address = val(&f, "address");
    let s = match service(&ctx, &id).await {
        Ok(s) => s,
        Err(e) => return ui::failed("허용 주소 변경", e),
    };
    if s.s("name") == "www" && !address.is_empty() && !flag(&f, "confirmed") {
        let mut r = render(Confirm {
            title: "웹 서비스 접근 제한".into(),
            message: format!("rosebud 서버가 도는 장비(이 화면을 띄운 컴퓨터가 아니라 서버의 IP)가 {address} 범위 밖이면 화면이 멈춥니다."),
            ok: "적용".into(),
            action: format!("/system/service/addr?id={}", ui::urlenc(&id)),
            address,
        });
        let h = r.headers_mut();
        h.insert("hx-retarget", HeaderValue::from_static("#modal"));
        h.insert("hx-reswap", HeaderValue::from_static("innerHTML"));
        return r;
    }
    let label = format!("{} 허용 주소 변경", s.s("name"));
    let body = json!({ "address": address });
    ui::done(
        &label,
        ctx.change(Method::PATCH, &format!("ip/service/{id}"), Some(body), &label).await,
    )
}

// ---------- 사용자 ----------

async fn user(ctx: &Ctx, id: &str) -> Result<Row, UiError> {
    if !ui::valid_id(id) {
        return Err(UiError("잘못된 사용자 id".into()));
    }
    ctx.one(&format!("user/{id}")).await
}

async fn password_dialog(ctx: Ctx, Query(q): Q) -> Page {
    let id = val(&q, "id");
    let u = user(&ctx, &id).await?;
    Ok(FormDialog::new(
        &format!("{} 비밀번호", u.s("name")),
        &format!("/system/password?id={}", ui::urlenc(&id)),
    )
    .ok("변경")
    .field(Field::password("p1", "새 비밀번호").required())
    .field(Field::password("p2", "한 번 더").required())
    .into_response())
}

/// 이 세션을 끝내고 로그인 화면으로 보낸다(비밀번호 변경·재부팅 뒤).
fn logout(ctx: &Ctx, headers: &HeaderMap) -> Response {
    ctx.state.sessions.remove(&ctx.sid);
    let mut c = format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0");
    let https = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https");
    if https || ctx.state.cfg.cookie_secure {
        c.push_str("; Secure");
    }
    let mut r = StatusCode::NO_CONTENT.into_response();
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&c) {
        h.insert(header::SET_COOKIE, v);
    }
    h.insert("hx-redirect", HeaderValue::from_static("/login"));
    r
}

async fn password(ctx: Ctx, headers: HeaderMap, Query(q): Q, Form(f): F) -> Response {
    let id = val(&q, "id");
    // 비밀번호는 앞뒤 공백도 그대로 쓴다.
    let p1 = f.get("p1").cloned().unwrap_or_default();
    let p2 = f.get("p2").cloned().unwrap_or_default();
    if p1.is_empty() || p1 != p2 {
        return ui::toast("bad", "비밀번호가 비어 있거나 서로 다릅니다", None);
    }
    let u = match user(&ctx, &id).await {
        Ok(u) => u,
        Err(e) => return ui::failed("비밀번호 변경", e),
    };
    let label = format!("{} 비밀번호 변경", u.s("name"));
    let r = ctx
        .change(Method::POST, "user/set", Some(json!({ ".id": id, "password": p1 })), &label)
        .await;
    match r {
        Ok(_) if u.s("name") == ctx.session.user => logout(&ctx, &headers),
        r => ui::done(&label, r),
    }
}

// ---------- 백업 ----------

async fn export(ctx: Ctx) -> Response {
    let n = format!("ui-{}", fmt::stamp());
    let label = format!("설정 {n}.rsc 내보내기");
    ui::done(&label, ctx.change(Method::POST, "export", Some(json!({ "file": n })), &label).await)
}

async fn backup(ctx: Ctx) -> Response {
    let n = format!("ui-{}", fmt::stamp());
    let label = format!("백업 {n}.backup 생성");
    ui::done(
        &label,
        ctx.change(Method::POST, "system/backup/save", Some(json!({ "name": n })), &label)
            .await,
    )
}

// ---------- 재부팅 ----------

async fn reboot(ctx: Ctx, headers: HeaderMap) -> Response {
    let label = "재부팅";
    match ctx.change(Method::POST, "system/reboot", Some(json!({})), label).await {
        // 라우터가 받아들이면 곧 끊기므로 로그아웃한다.
        Ok(_) => logout(&ctx, &headers),
        Err(e) => ui::failed(label, e),
    }
}
