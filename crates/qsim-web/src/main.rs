//! `qsim-web` — веб-клиент QTlab: перенос Django-приложения (`myproject`)
//! на axum: авторизация, проекты, файлы, шаблоны, статика и media.
//!
//! Запуск: `cargo run -p qsim-web` → http://127.0.0.1:8081/
//! (8080 занят qsim-server; адрес переопределяется `QSIM_WEB_ADDR`,
//!  каталог данных — `QSIM_WEB_DATA`, по умолчанию `./data`).

mod auth;
mod datetime;
mod model;
mod render;
mod routes;
mod session;
mod state;
mod store;

use std::net::SocketAddr;
use std::path::PathBuf;

use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let state = state::AppState::new().expect("не удалось подготовить каталог данных");
    let media_dir = absolutize(state.media_dir.clone());
    let static_dir = absolutize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static"));

    // Статика Django (`STATIC_URL=/static/`) и медиа (`MEDIA_URL=/media/`).
    let app = routes::router()
        .nest_service("/static", ServeDir::new(static_dir))
        .nest_service("/media", ServeDir::new(media_dir))
        .with_state(state);

    let addr = std::env::var("QSIM_WEB_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8081)));

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("не удалось занять адрес");
    println!("qsim-web слушает http://{addr}/");
    axum::serve(listener, app)
        .await
        .expect("сервер завершился с ошибкой");
}

/// Относительные пути (./data/media) превращаем в абсолютные — ServeDir
/// работает от текущего каталога процесса.
fn absolutize(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}
