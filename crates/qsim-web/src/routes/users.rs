//! Пользователи: перенос `users/views.py` + валидации из `users/forms.py`.

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;
use serde_json::json;

use crate::auth::{current_user, hash_password, require_user, verify_password};
use crate::datetime::now_iso;
use crate::model::{User, ROLE_CHOICES};
use crate::render::{csrf_failure, flash, html, redirect};
use crate::session::SessionStore;
use crate::state::{base_context, AppState};

/// Форма регистрации (`CustomUserCreationForm`); поля с `default` — как будто
/// пустые строки (Django `required=False` для части полей).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RegisterForm {
    pub username: String,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: String,
    pub email: String,
    pub phone: String,
    pub organization: String,
    pub position: String,
    pub role: String,
    pub password1: String,
    pub password2: String,
    pub csrfmiddlewaretoken: String,
}

/// Форма входа (`CustomAuthenticationForm` без капчи — капча не переносится).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct LoginForm {
    pub username: String,
    pub password: String,
    pub csrfmiddlewaretoken: String,
}

pub(crate) type Errors = BTreeMap<String, Vec<String>>;

pub(crate) fn err(map: &mut Errors, field: &str, message: impl Into<String>) {
    map.entry(field.to_string())
        .or_default()
        .push(message.into());
}

pub(crate) fn nonempty(s: &str) -> Option<String> {
    let t = s.trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// Проверка CSRF-токена формы (Django `csrfmiddlewaretoken`).
pub(crate) fn csrf_ok(sess: &crate::session::Session, submitted: &str) -> bool {
    SessionStore::csrf_ok(sess, Some(submitted))
}

// ------------------------------------------------------------- GET /users/register/

pub async fn register_form(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let ctx = json!({ "errors": {}, "values": {} });
    html(&state, &sid, &mut sess, "users/register.html", ctx)
}

// ------------------------------------------------------------ POST /users/register/

pub async fn register_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<RegisterForm>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);

    if !csrf_ok(&sess, &form.csrfmiddlewaretoken) {
        return csrf_failure();
    }

    let mut errors = Errors::new();
    let values = json!({
        "username": form.username,
        "last_name": form.last_name,
        "first_name": form.first_name,
        "middle_name": form.middle_name,
        "email": form.email,
        "phone": form.phone,
        "organization": form.organization,
        "position": form.position,
        "role": form.role,
    });

    // Валидации CustomUserCreationForm
    if form.last_name.trim().is_empty() {
        err(&mut errors, "last_name", "Это поле обязательно.");
    }
    if form.first_name.trim().is_empty() {
        err(&mut errors, "first_name", "Это поле обязательно.");
    }
    let email = form.email.trim().to_string();
    if email.is_empty() {
        err(&mut errors, "email", "Это поле обязательно.");
    } else if !email.contains('@') || email.starts_with('@') || email.ends_with('@') {
        err(&mut errors, "email", "Введите корректный адрес электронной почты.");
    } else if state.users.by_email(&email).is_some() {
        err(&mut errors, "email", "Пользователь с таким email уже существует.");
    }
    if form.phone.trim().len() > 17 {
        err(
            &mut errors,
            "phone",
            "Убедитесь, что это значение не длиннее 17 символов.",
        );
    }
    if form.password1.len() < 8 {
        err(
            &mut errors,
            "password1",
            "Пароль должен содержать минимум 8 символов.",
        );
    }
    if form.password1 != form.password2 {
        err(&mut errors, "password2", "Пароли не совпадают.");
    }
    let role = if form.role.is_empty() {
        "student".to_string()
    } else {
        form.role.clone()
    };
    if !ROLE_CHOICES.iter().any(|(k, _)| *k == role) {
        err(&mut errors, "role", "Выберите корректную роль.");
    }

    if !errors.is_empty() {
        let ctx = json!({ "errors": errors, "values": values });
        return html(&state, &sid, &mut sess, "users/register.html", ctx);
    }

    // Автозаполнение username из email + уникальность суффиксом (forms.py save()).
    let mut username = form.username.trim().to_string();
    if username.is_empty() {
        username = email.split('@').next().unwrap_or("user").to_string();
    }
    let original = username.clone();
    let mut counter = 1;
    while state.users.by_username(&username).is_some() {
        username = format!("{original}{counter}");
        counter += 1;
    }

    let user = User {
        id: String::new(),
        username,
        email,
        password_hash: hash_password(&form.password1),
        last_name: form.last_name.trim().to_string(),
        first_name: form.first_name.trim().to_string(),
        middle_name: nonempty(&form.middle_name),
        phone: nonempty(&form.phone),
        organization: nonempty(&form.organization),
        position: nonempty(&form.position),
        role,
        created_at: now_iso(),
        avatar: None,
        email_confirmed: false,
        account_status: "active".into(),
        last_login: None,
        projects_public_by_default: false,
        email_notifications: true,
        last_activity: None,
    };

    match state.users.insert(user) {
        Some(saved) => {
            sess.user_id = Some(saved.id);
            flash(&mut sess, "success", "Регистрация прошла успешно!");
            redirect(&state, &sid, &mut sess, "/users/profile/")
        }
        None => {
            err(&mut errors, "email", "Пользователь с таким email уже существует.");
            let ctx = json!({ "errors": errors, "values": values });
            html(&state, &sid, &mut sess, "users/register.html", ctx)
        }
    }
}


// ---------------------------------------------------------------- GET /users/login/

pub async fn login_form(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    html(&state, &sid, &mut sess, "users/login.html", json!({}))
}

// --------------------------------------------------------------- POST /users/login/

pub async fn login_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<LoginForm>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);

    if !csrf_ok(&sess, &form.csrfmiddlewaretoken) {
        return csrf_failure();
    }

    let user = state.users.by_username(form.username.trim());
    let ok = user
        .as_ref()
        .is_some_and(|u| verify_password(&form.password, &u.password_hash))
        && user.as_ref().is_some_and(|u| u.account_status != "blocked");

    match (ok, user) {
        (true, Some(mut user)) => {
            user.last_login = Some(now_iso());
            user.last_activity = Some(now_iso());
            state.users.update(user.clone());
            sess.user_id = Some(user.id);
            flash(&mut sess, "success", format!("Добро пожаловать, {}!", user.username));
            redirect(&state, &sid, &mut sess, "/")
        }
        _ => {
            flash(&mut sess, "error", "Неверное имя пользователя или пароль");
            redirect(&state, &sid, &mut sess, "/users/login/")
        }
    }
}

// --------------------------------------------------------------- GET /users/logout/

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    // Django: logout() удаляет сессию — чистим хранилище и заводим новую.
    let (old_sid, _, fresh) = state.sessions.begin(&headers);
    if !fresh {
        state.sessions.clear(&old_sid);
    }
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    flash(&mut sess, "info", "Вы успешно вышли из системы");
    redirect(&state, &sid, &mut sess, "/")
}

// -------------------------------------------------------------- GET /users/profile/

pub async fn profile(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let user = current_user(&state, Some(&user_id));
    let ctx = base_context(user.as_ref());
    html(&state, &sid, &mut sess, "users/profile.html", ctx)
}

// -------------------------------------------------------------- GET /users/settings/

pub async fn settings(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let user = current_user(&state, Some(&user_id));
    let mut ctx = base_context(user.as_ref());
    // social_django не переносим — список подключённых провайдеров всегда пуст.
    ctx["connected_socials"] = json!([]);
    html(&state, &sid, &mut sess, "users/settings.html", ctx)
}


// -------------------------------------------------------- POST /users/settings/update/

/// Обновление профиля (`update_profile`): поля + загрузка аватара (multipart).
pub async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };

    let mut fields: BTreeMap<String, String> = Default::default();
    let mut token = String::new();
    let mut avatar: Option<(String, Vec<u8>)> = None;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(err) => {
                flash(&mut sess, "error", format!("Ошибка чтения формы: {err}"));
                return redirect(&state, &sid, &mut sess, "/users/settings/");
            }
        };
        let name = field.name().unwrap_or("").to_string();
        if name == "avatar" {
            let content_type = field
                .content_type()
                .map(str::to_string)
                .unwrap_or_else(|| "application/octet-stream".into());
            match field.bytes().await {
                Ok(bytes) if !bytes.is_empty() => avatar = Some((content_type, bytes.to_vec())),
                _ => {}
            }
        } else {
            match field.text().await {
                Ok(text) => {
                    if name == "csrfmiddlewaretoken" {
                        token = text;
                    } else {
                        fields.insert(name, text);
                    }
                }
                Err(err) => {
                    flash(&mut sess, "error", format!("Ошибка чтения поля: {err}"));
                    return redirect(&state, &sid, &mut sess, "/users/settings/");
                }
            }
        }
    }

    if !csrf_ok(&sess, &token) {
        return csrf_failure();
    }
    let Some(mut user) = current_user(&state, Some(&user_id)) else {
        return redirect(&state, &sid, &mut sess, "/users/login/");
    };

    // Валидации ProfileEditForm: email обязателен и уникален (кроме себя).
    let email = fields.get("email").map(String::as_str).unwrap_or("").trim().to_string();
    if email.is_empty() || !email.contains('@') {
        flash(&mut sess, "error", "Введите корректный адрес электронной почты.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }
    if state
        .users
        .by_email(&email)
        .is_some_and(|other| other.id != user.id)
    {
        flash(&mut sess, "error", "Этот email уже используется другим пользователем.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }
    // clean_phone: убираем всё кроме цифр и «+», затем формат ^\+?\d{10,15}$.
    let phone_raw = fields.get("phone").map(String::as_str).unwrap_or("");
    let phone_digits: String = phone_raw.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
    let phone = if phone_digits.is_empty() {
        None
    } else if phone_digits.chars().all(|c| c.is_ascii_digit() || c == '+')
        && phone_digits.trim_start_matches('+').len() >= 10
        && phone_digits.len() <= 16
        && !phone_digits.contains("++")
    {
        Some(phone_digits)
    } else {
        flash(&mut sess, "error", "Некорректный формат телефона.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    };

    let role = fields
        .get("role")
        .cloned()
        .unwrap_or_else(|| "student".to_string());
    if !ROLE_CHOICES.iter().any(|(k, _)| *k == role) {
        flash(&mut sess, "error", "Выберите корректную роль.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }

    user.last_name = fields.get("last_name").map(String::as_str).unwrap_or("").trim().to_string();
    user.first_name = fields.get("first_name").map(String::as_str).unwrap_or("").trim().to_string();
    user.middle_name = fields.get("middle_name").and_then(|s| nonempty(s));
    user.email = email;
    user.phone = phone;
    user.organization = fields.get("organization").and_then(|s| nonempty(s));
    user.position = fields.get("position").and_then(|s| nonempty(s));
    user.role = role;

    if let Some((content_type, bytes)) = avatar {
        let ext = match content_type.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => "img",
        };
        let avatars = state.media_dir.join("avatars");
        if let Err(err) = std::fs::create_dir_all(&avatars) {
            flash(&mut sess, "error", format!("Не удалось сохранить аватар: {err}"));
        } else {
            let filename = format!("{}-{:.8}.{ext}", user.id, crate::store::new_token());
            match std::fs::write(avatars.join(&filename), &bytes) {
                Ok(()) => user.avatar = Some(format!("/media/avatars/{filename}")),
                Err(err) => flash(&mut sess, "error", format!("Не удалось сохранить аватар: {err}")),
            }
        }
    }

    state.users.update(user);
    flash(&mut sess, "success", "Профиль успешно обновлен!");
    redirect(&state, &sid, &mut sess, "/users/settings/")
}


// ----------------------------------------------- POST /users/settings/change-password/

/// Смена пароля (`change_password`): проверка старого, min 8, совпадение.
pub async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<PasswordChangeForm>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    if !csrf_ok(&sess, &form.csrfmiddlewaretoken) {
        return csrf_failure();
    }
    let Some(mut user) = current_user(&state, Some(&user_id)) else {
        return redirect(&state, &sid, &mut sess, "/users/login/");
    };

    if !verify_password(&form.old_password, &user.password_hash) {
        flash(&mut sess, "error", "Неверный текущий пароль.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }
    if form.new_password1.len() < 8 {
        flash(&mut sess, "error", "Пароль должен содержать минимум 8 символов.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }
    if form.new_password1 != form.new_password2 {
        flash(&mut sess, "error", "Новые пароли не совпадают.");
        return redirect(&state, &sid, &mut sess, "/users/settings/");
    }

    user.password_hash = hash_password(&form.new_password1);
    state.users.update(user);
    flash(&mut sess, "success", "Пароль успешно изменен!");
    redirect(&state, &sid, &mut sess, "/users/settings/")
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PasswordChangeForm {
    pub old_password: String,
    pub new_password1: String,
    pub new_password2: String,
    pub csrfmiddlewaretoken: String,
}

// ------------------------------------- GET /users/settings/connect|disconnect/{provider}/

/// Подключение соцсети: `social_django` не переносим — честная заглушка.
pub async fn connect_social(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(provider): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if require_user(&state, sess.user_id.as_deref()).is_err() {
        return redirect(&state, &sid, &mut sess, "/users/login/");
    }
    flash(
        &mut sess,
        "info",
        format!("Вход через «{provider}» пока не подключён (заглушка OAuth)."),
    );
    redirect(&state, &sid, &mut sess, "/users/settings/")
}

pub async fn disconnect_social(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(provider): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if require_user(&state, sess.user_id.as_deref()).is_err() {
        return redirect(&state, &sid, &mut sess, "/users/login/");
    }
    flash(
        &mut sess,
        "info",
        format!("Провайдер «{provider}» не был подключён (заглушка OAuth)."),
    );
    redirect(&state, &sid, &mut sess, "/users/settings/")
}

