mod assets;
mod config;
mod journal;
mod model;
mod ops;
mod pages;
mod router;
mod session;
mod ui;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Router as Http,
    extract::DefaultBodyLimit,
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
    routing::get,
};

use config::Config;
use journal::Journal;
use router::Router;
use session::Sessions;

pub struct AppState {
    pub cfg: Config,
    pub router: Router,
    pub sessions: Sessions,
    pub journal: Journal,
}

#[tokio::main]
async fn main() {
    // TLS 암호 구현은 ring 하나만 쓴다(aws-lc 보다 바이너리가 작다).
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = Config::load();
    let journal = Journal::open(&cfg.data_dir).unwrap_or_else(|e| panic!("DATA_DIR({}) 를 쓸 수 없음: {e}", cfg.data_dir.display()));
    let extra_ca = cfg.router_ca_file.as_ref().map(|path| {
        let pem = std::fs::read(path).unwrap_or_else(|e| panic!("ROUTER_CA_FILE({}) 를 읽을 수 없음: {e}", path.display()));
        reqwest::Certificate::from_pem(&pem).unwrap_or_else(|e| panic!("ROUTER_CA_FILE({}) 이 PEM 인증서가 아님: {e}", path.display()))
    });
    let state = Arc::new(AppState {
        router: Router::new(cfg.router.clone(), cfg.router_insecure_tls, extra_ca),
        sessions: Sessions::new(cfg.session_idle, cfg.session_max),
        journal,
        cfg,
    });

    let sweeper = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            sweeper.sessions.sweep();
        }
    });

    let app = Http::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/static/{*path}", get(assets::serve))
        .merge(pages::routes())
        .layer(middleware::from_fn(security_headers))
        .layer(tower_http::compression::CompressionLayer::new())
        .layer(DefaultBodyLimit::max(1_000_000))
        .with_state(state.clone());

    let addr = format!("{}:{}", state.cfg.host, state.cfg.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("{addr} 에 바인드할 수 없음: {e}"));
    println!("rosebud → http://{addr}  (router {})", state.cfg.router);
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("서버 오류");
}

/// 모든 응답에 붙이는 보안 헤더. CSP 로 외부 리소스 로드를 막는다.
async fn security_headers(req: axum::extract::Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(assets::CSP));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    res
}
