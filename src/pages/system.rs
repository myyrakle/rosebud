//! 시스템 화면. (옮기는 중)

use std::sync::Arc;

use askama::Template;
use axum::{Router, routing::get};

use crate::{
    AppState,
    ui::{Ctx, Page, Shell, render},
};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/system", get(page))
}

#[derive(Template)]
#[template(path = "pages/system.html")]
struct View {
    shell: Shell,
}

async fn page(ctx: Ctx) -> Page {
    Ok(render(View {
        shell: ctx.shell("/system").await,
    }))
}
