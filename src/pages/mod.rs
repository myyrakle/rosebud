//! 화면별 핸들러. 페이지 하나 = 모듈 하나 + templates/pages/<이름>*.html.

pub mod changes;
pub mod devices;
pub mod firewall;
pub mod login;
pub mod logs;
pub mod overview;
pub mod ports;
pub mod raw;
pub mod system;
pub mod vpn;
pub mod wan;

use std::sync::Arc;

use axum::Router;

use crate::AppState;

/// 모든 화면 경로. 각 모듈의 `routes()` 를 합친다.
pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .merge(login::routes())
        .merge(overview::routes())
        .merge(devices::routes())
        .merge(wan::routes())
        .merge(vpn::routes())
        .merge(ports::routes())
        .merge(firewall::routes())
        .merge(logs::routes())
        .merge(system::routes())
        .merge(raw::routes())
        .merge(changes::routes())
}
