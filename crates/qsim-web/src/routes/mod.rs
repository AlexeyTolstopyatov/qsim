//! Маршруты веб-клиента — структура 1-в-1 с Django `urls.py`
//! (`myproject/urls.py`, `users/urls.py`, `projects/urls.py`).

pub mod projects;
pub mod users;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::Router;

use crate::auth::current_user;
use crate::render::{flash, html, redirect};
use crate::state::{base_context, AppState};

/// Маршрутизатор приложения (статика подключается в `main.rs`).
pub fn router() -> Router<AppState> {
    Router::new()
        // myproject/urls.py: path('', views.home_view)
        .route("/", get(home))
        // users/urls.py
        .route(
            "/users/register/",
            get(users::register_form).post(users::register_submit),
        )
        .route("/users/login/", get(users::login_form).post(users::login_submit))
        .route("/users/logout/", get(users::logout))
        .route("/users/profile/", get(users::profile))
        .route("/users/settings/", get(users::settings))
        .route("/users/settings/update/", post(users::update_profile))
        .route(
            "/users/settings/change-password/",
            post(users::change_password),
        )
        .route(
            "/users/settings/connect/{provider}/",
            get(users::connect_social),
        )
        .route(
            "/users/settings/disconnect/{provider}/",
            get(users::disconnect_social),
        )
        // projects/urls.py
        .route("/projects", get(projects::list))
        .route("/projects/", get(projects::list))
        .route(
            "/projects/create/",
            get(projects::create_form).post(projects::create_submit),
        )
        .route(
            "/projects/save-test/",
            get(projects::save_test).post(projects::save_test),
        )
        .route("/projects/{id}/", get(projects::detail))
        .route(
            "/projects/{id}/edit/",
            get(projects::edit_form).post(projects::edit_submit),
        )
        .route("/projects/{id}/duplicate/", get(projects::duplicate))
        .route("/projects/{id}/delete/", get(projects::delete))
        .route("/projects/{id}/upload/", post(projects::upload))
        .route(
            "/projects/{id}/download/{filename}/",
            get(projects::download),
        )
        .route("/projects/{id}/export/json/", get(projects::export_json))
        // Заглушки Django-приложений, которые не переносим (OAuth/social_django)
        .route("/oauth/{*path}", get(oauth_stub))
        .route("/admin/{*rest}", get(admin_stub))
}

/// Главная страница (`home.html`): контент зависит от авторизации.
async fn home(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user = current_user(&state, sess.user_id.as_deref());
    let ctx = base_context(user.as_ref());
    html(&state, &sid, &mut sess, "home.html", ctx)
}

/// Заглушка OAuth (`social_django` не переносим): сообщение и на вход.
async fn oauth_stub(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    flash(
        &mut sess,
        "info",
        "Вход через соцсети пока не подключён — используйте логин и пароль.",
    );
    redirect(&state, &sid, &mut sess, "/users/login/")
}

/// Заглушка Django admin.
async fn admin_stub() -> impl IntoResponse {
    (
        axum::http::StatusCode::NOT_FOUND,
        "Django admin не переносится в qsim-web",
    )
}
