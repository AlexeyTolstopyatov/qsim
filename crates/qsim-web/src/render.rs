//! Формирование HTTP-ответов: рендер шаблона с базовым контекстом,
//! flash-сообщения и редиректы (аналог Django `render()`/`redirect()`).

use axum::http::header::{LOCATION, SET_COOKIE};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use minijinja::value::Serde;

use crate::session::{set_cookie_header, Flash, Session};
use crate::state::AppState;

/// Сохраняет сессию и добавляет flash-сообщение (Django `messages.*`).
pub fn flash(session: &mut Session, tag: &str, text: impl Into<String>) {
    session.messages.push(Flash {
        tag: tag.to_string(),
        text: text.into(),
    });
}

/// HTML-страница: шаблон + базовый контекст (user/messages/csrf), с сохранением
/// сессии и выдачей cookie.
pub fn html(
    state: &AppState,
    sid: &str,
    session: &mut Session,
    template: &str,
    mut ctx: serde_json::Value,
) -> Response {
    let messages: Vec<serde_json::Value> = session
        .messages
        .drain(..)
        .map(|m| serde_json::json!({ "tag": m.tag, "text": m.text }))
        .collect();
    let csrf = session.csrf.clone();

    // «user» для layout.html: подставляем, если страница его не передала.
    if ctx.get("user").is_none() {
        let viewer = crate::auth::current_user(state, session.user_id.as_deref());
        let user_ctx = match viewer.as_ref() {
            Some(u) => u.to_ctx(),
            None => crate::model::anonymous_ctx(),
        };
        if let Some(map) = ctx.as_object_mut() {
            map.insert("user".into(), user_ctx);
        }
    }
    if let Some(map) = ctx.as_object_mut() {
        map.insert("messages".into(), serde_json::json!(messages));
        map.insert("csrf_token".into(), serde_json::json!(csrf));
    } else {
        ctx = serde_json::json!({
            "messages": messages,
            "csrf_token": csrf,
        });
    }

    state.sessions.save(sid, session.clone());

    let rendered = state
        .templates
        .get_template(template)
        .and_then(|t| t.render(Serde(&ctx)));

    match rendered {
        Ok(body) => (
            [(SET_COOKIE, set_cookie_header(sid))],
            Html(body),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(SET_COOKIE, set_cookie_header(sid))],
            format!("Ошибка шаблона {template}: {err}"),
        )
            .into_response(),
    }
}

/// 302-редирект с сохранением сессии/cookie (Django `redirect()`).
pub fn redirect(state: &AppState, sid: &str, session: &mut Session, location: &str) -> Response {
    state.sessions.save(sid, session.clone());
    (
        StatusCode::FOUND,
        [
            (LOCATION, location.to_string()),
            (SET_COOKIE, set_cookie_header(sid)),
        ],
    )
        .into_response()
}

/// 403: нарушение CSRF-проверки.
pub fn csrf_failure() -> Response {
    (StatusCode::FORBIDDEN, "CSRF-токен отсутствует или неверен").into_response()
}
