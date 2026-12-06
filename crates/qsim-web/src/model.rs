//! Модели данных: перенос `users.models.CustomUser` и «проектов» из MongoDB
//! (`projects_collection`) в сериализуемые структуры (хранение — JSON-файлы).

use serde::{Deserialize, Serialize};

/// Роль пользователя: `CustomUser.ROLE_CHOICES`.
pub const ROLE_CHOICES: [(&str, &str); 5] = [
    ("school", "Школьник"),
    ("student", "Студент"),
    ("teacher", "Преподаватель"),
    ("employee", "Сотрудник профильного предприятия"),
    ("admin", "Администратор"),
];

pub fn role_display(role: &str) -> &'static str {
    ROLE_CHOICES
        .iter()
        .find(|(k, _)| *k == role)
        .map(|(_, v)| *v)
        .unwrap_or("Не указана")
}

/// Пользователь (аналог `CustomUser` из MySQL; пароль — argon2-хеш).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: String,
    #[serde(rename = "password_hash")]
    pub password_hash: String,
    pub last_name: String,
    pub first_name: String,
    #[serde(default)]
    pub middle_name: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub organization: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default = "default_role")]
    pub role: String,
    pub created_at: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub email_confirmed: bool,
    #[serde(default = "default_account_status")]
    pub account_status: String,
    #[serde(default)]
    pub last_login: Option<String>,
    #[serde(default)]
    pub projects_public_by_default: bool,
    #[serde(default = "default_true")]
    pub email_notifications: bool,
    #[serde(default)]
    pub last_activity: Option<String>,
}

fn default_role() -> String {
    "student".to_string()
}
fn default_account_status() -> String {
    "active".to_string()
}
fn default_true() -> bool {
    true
}

impl User {
    /// Вычисляемое `full_name` (Django-property, в шаблонах `get_full_name_display`).
    pub fn full_name(&self) -> String {
        let mut s = format!("{} {}", self.last_name, self.first_name);
        if let Some(m) = &self.middle_name {
            if !m.is_empty() {
                s.push(' ');
                s.push_str(m);
            }
        }
        s.trim().to_string()
    }

    /// «Имя Отчество» (`get_short_name`).
    pub fn short_name(&self) -> String {
        match &self.middle_name {
            Some(m) if !m.is_empty() => format!("{} {}", self.first_name, m),
            _ => self.first_name.clone(),
        }
    }

    /// Инициалы для заглушки аватара: первые буквы имени и фамилии.
    pub fn initials(&self) -> String {
        let mut s = String::new();
        if let Some(c) = self.first_name.chars().next() {
            s.push(c.to_ascii_uppercase());
        }
        if let Some(c) = self.last_name.chars().next() {
            s.push(c.to_ascii_uppercase());
        }
        s
    }

    /// Вид пользователя для шаблонов (аналог объекта `user` в контексте Django).
    pub fn to_ctx(&self) -> serde_json::Value {
        serde_json::json!({
            "is_authenticated": true,
            "id": self.id,
            "username": self.username,
            "email": self.email,
            "last_name": self.last_name,
            "first_name": self.first_name,
            "middle_name": self.middle_name,
            "phone": self.phone,
            "organization": self.organization,
            "position": self.position,
            "role": self.role,
            "role_display": role_display(&self.role),
            "full_name": self.full_name(),
            "short_name": self.short_name(),
            "initials": self.initials(),
            "avatar": self.avatar,
            "created_at": self.created_at,
            "last_login": self.last_login,
        })
    }
}

/// Гость (для `{% if user.is_authenticated %}` в layout/home).
pub fn anonymous_ctx() -> serde_json::Value {
    serde_json::json!({ "is_authenticated": false })
}

/// Файл проекта (аналог записи в `project['files']` из MongoDB).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectFile {
    pub filename: String,
    /// Путь вида `/media/projects/{project_id}/{filename}` (как у Django `MEDIA_URL`).
    pub path: String,
    pub size: u64,
    #[serde(rename = "type")]
    pub content_type: String,
    pub uploaded_at: String,
}

/// Проект (`projects_collection.insert_one` → JSON-запись).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub user_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    /// `config` — произвольный JSON (поле `config` у Django).
    #[serde(default)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub results: serde_json::Value,
    #[serde(default)]
    pub files: Vec<ProjectFile>,
}
