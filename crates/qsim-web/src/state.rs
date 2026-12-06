//! Глобальное состояние веб-клиента и окружение шаблонов (minijinja).

use std::path::PathBuf;
use std::sync::Arc;

use minijinja::value::Value as MjValue;
use minijinja::Environment;
use serde_json::json;

use crate::datetime::{django_date_format, format_django};
use crate::session::SessionStore;
use crate::store::{ProjectsStore, UsersStore};

/// Корень данных веб-клиента (users.json, projects.json, media/).
fn data_dir() -> PathBuf {
    std::env::var_os("QSIM_WEB_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data"))
}

#[derive(Clone)]
pub struct AppState {
    pub users: UsersStore,
    pub projects: ProjectsStore,
    pub sessions: SessionStore,
    pub templates: Arc<Environment<'static>>,
    pub media_dir: PathBuf,
}

impl AppState {
    pub fn new() -> std::io::Result<Self> {
        let data = data_dir();
        std::fs::create_dir_all(&data)?;
        let media = data.join("media");
        std::fs::create_dir_all(&media)?;

        Ok(Self {
            users: UsersStore::open(data.join("users.json")),
            projects: ProjectsStore::open(data.join("projects.json")),
            sessions: SessionStore::default(),
            templates: Arc::new(build_env()),
            media_dir: media,
        })
    }
}

/// Окружение шаблонов: Django-шаблоны (совместимый Jinja-синтаксис) + свои фильтры.
fn build_env() -> Environment<'static> {
    let mut env = Environment::new();

    env.add_template("layout.html", include_str!("../templates/layout.html"))
        .expect("layout.html");
    env.add_template("home.html", include_str!("../templates/home.html"))
        .expect("home.html");
    env.add_template("users/login.html", include_str!("../templates/users/login.html"))
        .expect("login.html");
    env.add_template(
        "users/register.html",
        include_str!("../templates/users/register.html"),
    )
    .expect("register.html");
    env.add_template(
        "users/profile.html",
        include_str!("../templates/users/profile.html"),
    )
    .expect("profile.html");
    env.add_template(
        "users/settings.html",
        include_str!("../templates/users/settings.html"),
    )
    .expect("settings.html");
    env.add_template("projects/list.html", include_str!("../templates/projects/list.html"))
        .expect("list.html");
    env.add_template(
        "projects/create.html",
        include_str!("../templates/projects/create.html"),
    )
    .expect("create.html");
    env.add_template(
        "projects/detail.html",
        include_str!("../templates/projects/detail.html"),
    )
    .expect("detail.html");
    env.add_template("projects/edit.html", include_str!("../templates/projects/edit.html"))
        .expect("edit.html");

    // Django `date`-фильтр: date("d.m.Y H:i") — свой парсер, без chrono.
    env.add_filter("date", |value: MjValue, format: String| -> MjValue {
        let Some(s) = value.as_str().map(str::to_string) else {
            return value; // None/undefined/не строка — как есть (поведение Django)
        };
        match format_django(&s, &django_date_format(&format)) {
            Some(out) => MjValue::from(out),
            None => value, // не разобрано — выводим исходное (напр., «Ещё не входил»)
        }
    });

    // Django `default`: срабатывает и на falsy ("" в дополнение к undefined).
    env.add_filter("default", |value: MjValue, fallback: MjValue| -> MjValue {
        let empty = value.is_undefined()
            || value.is_none()
            || value.as_str().is_some_and(str::is_empty);
        if empty { fallback } else { value }
    });

    // Django `truncatechars`.
    env.add_filter("truncatechars", |value: MjValue, max: usize| -> String {
        let s = value.as_str().unwrap_or("");
        if s.chars().count() <= max {
            s.to_string()
        } else {
            let cut: String = s.chars().take(max).collect();
            format!("{cut}…")
        }
    });

    // Django `filesizeformat` (бинарные единицы, как у Django).
    env.add_filter("filesizeformat", |value: MjValue| -> String {
        let n = value
            .as_i64()
            .or_else(|| {
                value
                    .as_str()
                    .and_then(|s| s.parse::<i64>().ok())
            })
            .unwrap_or(0);
        const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        let mut size = n as f64;
        let mut unit = 0;
        while size >= 1024.0 && unit < UNITS.len() - 1 {
            size /= 1024.0;
            unit += 1;
        }
        if unit == 0 {
            format!("{n} B")
        } else {
            format!("{size:.1} {}", UNITS[unit])
        }
    });

    env
}

/// Базовый контекст страницы: пользователь (или гость).
/// `messages` и `csrf_token` подставляет [`crate::render::html`].
pub fn base_context(user: Option<&crate::model::User>) -> serde_json::Value {
    let user_ctx = match user {
        Some(u) => u.to_ctx(),
        None => crate::model::anonymous_ctx(),
    };
    json!({ "user": user_ctx })
}
