//! Хранилища: JSON-файлы вместо MySQL (пользователи) и MongoDB (проекты).
//!
//! Осознанное упрощение переноса: внешние СУБД не тащим, но доступ изолирован
//! за API хранилищ — позже подключается `sqlx`/`mongodb` без переделки handlers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use crate::datetime::now_iso;
use crate::model::{Project, ProjectFile, User};

/// 24-символьный hex-id (формат MongoDB ObjectId — для совместимости URL).
pub fn new_object_id() -> String {
    let mut id = String::with_capacity(24);
    for _ in 0..24 {
        id.push_str(&format!("{:x}", rand::random::<u8>() & 0xf));
    }
    id
}

/// Токен (сессия/CSRF): 32 байта в hex.
pub fn new_token() -> String {
    let mut t = String::with_capacity(64);
    for _ in 0..32 {
        t.push_str(&format!("{:02x}", rand::random::<u8>()));
    }
    t
}

fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&tmp, path)
}

fn read_json_vec<T: serde::de::DeserializeOwned>(path: &Path) -> Vec<T> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- пользователи

#[derive(Clone)]
pub struct UsersStore {
    path: PathBuf,
    inner: Arc<RwLock<HashMap<String, User>>>,
}

impl UsersStore {
    pub fn open(path: PathBuf) -> Self {
        let users: HashMap<String, User> = read_json_vec::<User>(&path)
            .into_iter()
            .map(|u| (u.id.clone(), u))
            .collect();
        Self {
            path,
            inner: Arc::new(RwLock::new(users)),
        }
    }

    pub fn by_username(&self, username: &str) -> Option<User> {
        let guard = self.inner.read().unwrap();
        guard
            .values()
            .find(|u| u.username.eq_ignore_ascii_case(username))
            .cloned()
    }

    pub fn by_email(&self, email: &str) -> Option<User> {
        let guard = self.inner.read().unwrap();
        guard
            .values()
            .find(|u| u.email.eq_ignore_ascii_case(email))
            .cloned()
    }

    pub fn get(&self, id: &str) -> Option<User> {
        self.inner.read().unwrap().get(id).cloned()
    }

    /// Вставляет пользователя; None — если username/email заняты.
    pub fn insert(&self, mut user: User) -> Option<User> {
        let mut guard = self.inner.write().unwrap();
        let clash = guard.values().any(|u| {
            u.username.eq_ignore_ascii_case(&user.username)
                || u.email.eq_ignore_ascii_case(&user.email)
        });
        if clash {
            return None;
        }
        user.id = new_object_id();
        guard.insert(user.id.clone(), user.clone());
        let snapshot: Vec<User> = guard.values().cloned().collect();
        drop(guard);
        let _ = write_json_atomic(&self.path, &snapshot);
        Some(user)
    }

    pub fn update(&self, user: User) -> bool {
        let mut guard = self.inner.write().unwrap();
        if !guard.contains_key(&user.id) {
            return false;
        }
        guard.insert(user.id.clone(), user);
        let snapshot: Vec<User> = guard.values().cloned().collect();
        drop(guard);
        let _ = write_json_atomic(&self.path, &snapshot);
        true
    }
}

// -------------------------------------------------------------------- проекты

#[derive(Clone)]
pub struct ProjectsStore {
    path: PathBuf,
    inner: Arc<RwLock<Vec<Project>>>,
}

impl ProjectsStore {
    pub fn open(path: PathBuf) -> Self {
        let list = read_json_vec::<Project>(&path);
        Self {
            path,
            inner: Arc::new(RwLock::new(list)),
        }
    }

    fn persist(&self, guard: &std::sync::RwLockWriteGuard<'_, Vec<Project>>) {
        let _ = write_json_atomic(&self.path, &**guard);
    }

    /// Список проектов пользователя, сортировка `created_at` DESC (как в Django).
    pub fn list_for_user(&self, user_id: &str) -> Vec<Project> {
        let mut list: Vec<Project> = self
            .inner
            .read()
            .unwrap()
            .iter()
            .filter(|p| p.user_id == user_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub fn get(&self, id: &str) -> Option<Project> {
        self.inner.read().unwrap().iter().find(|p| p.id == id).cloned()
    }

    pub fn insert(&self, mut project: Project) -> Project {
        project.id = new_object_id();
        let mut guard = self.inner.write().unwrap();
        guard.push(project.clone());
        self.persist(&guard);
        project
    }

    pub fn update<F: FnOnce(&mut Project)>(&self, id: &str, mutate: F) -> Option<Project> {
        let mut guard = self.inner.write().unwrap();
        let found = match guard.iter_mut().find(|p| p.id == id) {
            Some(p) => p,
            None => return None,
        };
        mutate(found);
        found.updated_at = now_iso();
        let project = found.clone();
        self.persist(&guard);
        Some(project)
    }

    pub fn delete(&self, id: &str) -> Option<Project> {
        let mut guard = self.inner.write().unwrap();
        let pos = guard.iter().position(|p| p.id == id)?;
        let removed = guard.remove(pos);
        self.persist(&guard);
        Some(removed)
    }
}


// ------------------------------------------------------- файлы проектов (media)

/// Каталог файлов проекта: `media/projects/{id}` (аналог `MEDIA_ROOT`).
pub fn project_dir(media_root: &Path, project_id: &str) -> PathBuf {
    media_root.join("projects").join(project_id)
}

/// Удаление файлов проекта (Django: `shutil.rmtree(project_folder)`).
pub fn remove_project_dir(media_root: &Path, project_id: &str) {
    let _ = std::fs::remove_dir_all(project_dir(media_root, project_id));
}

/// Запись файла проекта; возвращает запись для `project['files']`.
pub fn save_project_file(
    media_root: &Path,
    project_id: &str,
    filename: &str,
    content_type: &str,
    data: &[u8],
) -> std::io::Result<ProjectFile> {
    let safe = sanitize_filename(filename);
    let dir = project_dir(media_root, project_id);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(&safe), data)?;
    Ok(ProjectFile {
        filename: safe.clone(),
        path: format!("/media/projects/{project_id}/{safe}"),
        size: data.len() as u64,
        content_type: content_type.to_string(),
        uploaded_at: now_iso(),
    })
}

/// Защита от path traversal: оставляем только базовое имя без `..` и разделителей.
pub fn sanitize_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches('.');
    if base.is_empty() {
        "file".to_string()
    } else {
        base.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_ids_are_24_hex() {
        let id = new_object_id();
        assert_eq!(id.len(), 24);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn sanitizes_traversal() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("a/b\\c.png"), "c.png");
    }

    #[test]
    fn stores_roundtrip() {
        let dir = std::env::temp_dir().join(format!("qsim-web-test-{}", new_token()));
        let users = UsersStore::open(dir.join("users.json"));
        let u = User {
            id: String::new(),
            username: "vasya".into(),
            email: "v@x.ru".into(),
            password_hash: "hash".into(),
            last_name: "Петров".into(),
            first_name: "Вася".into(),
            middle_name: None,
            phone: None,
            organization: None,
            position: None,
            role: "student".into(),
            created_at: now_iso(),
            avatar: None,
            email_confirmed: false,
            account_status: "active".into(),
            last_login: None,
            projects_public_by_default: false,
            email_notifications: true,
            last_activity: None,
        };
        let saved = users.insert(u).expect("вставка");
        assert_eq!(users.by_username("vasya").unwrap().id, saved.id);
        assert!(users.insert(saved.clone()).is_none(), "дубль username отклоняется");

        let projects = ProjectsStore::open(dir.join("projects.json"));
        let p = projects.insert(Project {
            id: String::new(),
            user_id: saved.id.clone(),
            name: "Тест".into(),
            description: String::new(),
            created_at: now_iso(),
            updated_at: now_iso(),
            config: serde_json::json!({}),
            results: serde_json::json!({}),
            files: vec![],
        });
        assert_eq!(projects.list_for_user(&saved.id).len(), 1);
        let file = save_project_file(&dir, &p.id, "../evil.json", "application/json", b"{}")
            .expect("файл");
        assert_eq!(file.filename, "evil.json");
        assert!(projects.delete(&p.id).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

