//! Аутентификация: argon2-хеши паролей и «требование входа» (Django `login_required`).

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::model::User;
use crate::state::AppState;

/// Хеширование пароля (Django PBKDF2 → argon2id, суммарно ~100 мс).
pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .expect("ошибка хеширования пароля")
}

/// Проверка пароля; невалидный хеш → false (без паники).
pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Аналог декоратора `@login_required`: либо id пользователя, либо редирект
/// на страницу входа (Django `LOGIN_URL = 'users:login'`).
pub fn require_user(state: &AppState, user_id: Option<&str>) -> Result<String, Response> {
    let id = user_id.and_then(|id| state.users.get(id));
    match id {
        Some(user) if user.account_status != "blocked" => Ok(user.id),
        _ => redirect_to_login(),
    }
}

pub fn redirect_to_login() -> Result<String, Response> {
    Err((
        StatusCode::FOUND,
        [(axum::http::header::LOCATION, "/users/login/")],
    )
        .into_response())
}

/// Активный пользователь из хранилища (если сессия указывает на удалённого — None).
pub fn current_user(state: &AppState, user_id: Option<&str>) -> Option<User> {
    user_id.and_then(|id| state.users.get(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let hash = hash_password("secret-пароль-8");
        assert!(verify_password("secret-пароль-8", &hash));
        assert!(!verify_password("wrong", &hash));
        assert!(!verify_password("secret-пароль-8", "не-хеш"));
    }
}
