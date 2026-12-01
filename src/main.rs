mod api;
mod assets;
mod config;
mod journal;
mod router;
mod session;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Router as Http,
    extract::DefaultBodyLimit,
    routing::{any, get, post},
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
        .route("/healthz", get(api::healthz))
        .route("/_local/login", post(api::login))
        .route("/_local/logout", post(api::logout))
        .route("/_local/session", get(api::session_info))
        .route("/_local/changes", get(api::changes))
        .route("/_local/undo", post(api::undo))
        .route("/_local/wg-keypair", post(api::wg_keypair))
        .route("/_local/{*rest}", any(api::not_found_api))
        .route("/api/{*rest}", any(api::proxy))
        .fallback(api::web)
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
