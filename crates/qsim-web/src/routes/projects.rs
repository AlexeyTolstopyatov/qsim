//! Проекты: перенос `projects/views.py` (CRUD, файлы, экспорт).

use axum::extract::{Path, State};
use axum::http::header::{ACCEPT, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::auth::{current_user, require_user};
use crate::datetime::now_iso;
use crate::model::Project;
use crate::render::{csrf_failure, flash, html, redirect};
use crate::session::Session;
use crate::state::{base_context, AppState};
use crate::store::{remove_project_dir, save_project_file, sanitize_filename};

/// `login_required` + владелец проекта (Django сверяет `project['user_id']`).
fn owned_project(
    state: &AppState,
    sid: &str,
    session: &mut Session,
    project_id: &str,
) -> Result<Project, Response> {
    let user_id = match require_user(state, session.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return Err(resp),
    };
    match state.projects.get(project_id) {
        Some(p) if p.user_id == user_id => Ok(p),
        _ => Err(redirect(state, sid, session, "/projects/")),
    }
}

// ---------------------------------------------------------------- GET /projects/

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let projects = state.projects.list_for_user(&user_id);
    let mut ctx = base_context(current_user(&state, Some(&user_id)).as_ref());
    ctx["projects"] = json!(projects);
    html(&state, &sid, &mut sess, "projects/list.html", ctx)
}

// -------------------------------------------------------- GET /projects/create/

pub async fn create_form(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if let Err(resp) = require_user(&state, sess.user_id.as_deref()) {
        return resp;
    }
    html(&state, &sid, &mut sess, "projects/create.html", json!({}))
}

// ------------------------------------------------------- POST /projects/create/

/// Создание проекта с загрузкой файлов (`project_create`, multipart).
pub async fn create_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };

    let mut fields: std::collections::BTreeMap<String, String> = Default::default();
    let mut token = String::new();
    let mut files: Vec<(String, String, Vec<u8>)> = Vec::new();

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(err) => {
                flash(&mut sess, "error", format!("Ошибка чтения формы: {err}"));
                return redirect(&state, &sid, &mut sess, "/projects/create/");
            }
        };
        let name = field.name().unwrap_or("").to_string();
        if name == "files" || name == "file" {
            let ctype = field
                .content_type()
                .map(str::to_string)
                .unwrap_or_else(|| "application/octet-stream".into());
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "file".into());
            match field.bytes().await {
                Ok(bytes) => files.push((filename, ctype, bytes.to_vec())),
                Err(err) => {
                    flash(&mut sess, "error", format!("Не удалось прочитать файл: {err}"));
                    return redirect(&state, &sid, &mut sess, "/projects/create/");
                }
            }
        } else {
            let text = field.text().await.unwrap_or_default();
            if name == "csrfmiddlewaretoken" {
                token = text;
            } else {
                fields.insert(name, text);
            }
        }
    }

    if !crate::routes::users::csrf_ok(&sess, &token) {
        return csrf_failure();
    }

    // json_data → config; невалидный JSON → {} (как `except: pass` в Django).
    let config = fields
        .get("json_data")
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    let name = fields
        .get("name")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Без названия")
        .to_string();
    let description = fields.get("description").cloned().unwrap_or_default();

    let now = now_iso();
    let mut project = state.projects.insert(Project {
        id: String::new(),
        user_id,
        name,
        description,
        created_at: now.clone(),
        updated_at: now,
        config,
        results: serde_json::json!({}),
        files: vec![],
    });

    // Файлы: сохраняем в media/projects/{id}/ и фиксируем в project['files'].
    if !files.is_empty() {
        let mut saved = Vec::with_capacity(files.len());
        for (filename, ctype, data) in files {
            match save_project_file(&state.media_dir, &project.id, &filename, &ctype, &data) {
                Ok(entry) => saved.push(entry),
                Err(err) => flash(&mut sess, "error", format!("Не удалось сохранить {filename}: {err}")),
            }
        }
        if !saved.is_empty() {
            project.files.extend(saved);
            let files = project.files.clone();
            state.projects.update(&project.id, |p| p.files = files);
        }
    }

    redirect(&state, &sid, &mut sess, "/projects/")
}

// ---------------------------------------------------------- GET /projects/{id}/

pub async fn detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let project = match owned_project(&state, &sid, &mut sess, &id) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let ctx = serde_json::json!({ "project": project });
    html(&state, &sid, &mut sess, "projects/detail.html", ctx)
}


// ---------------------------------------------------- GET|POST /projects/{id}/edit/

pub async fn edit_form(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let project = match owned_project(&state, &sid, &mut sess, &id) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let ctx = serde_json::json!({ "project": project });
    html(&state, &sid, &mut sess, "projects/edit.html", ctx)
}

/// `project_edit` POST: обновление имени/описания/конфигурации.
pub async fn edit_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    axum::extract::Form(form): axum::extract::Form<EditForm>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if !crate::routes::users::csrf_ok(&sess, &form.csrfmiddlewaretoken) {
        return csrf_failure();
    }
    if owned_project(&state, &sid, &mut sess, &id).is_err() {
        return redirect(&state, &sid, &mut sess, "/projects/");
    }

    let new_config = if form.json_data.trim().is_empty() {
        None
    } else {
        // Невалидный JSON → конфигурация не меняется (Django: `except: pass`).
        serde_json::from_str::<serde_json::Value>(&form.json_data).ok()
    };

    let updated = state.projects.update(&id, |p| {
        p.name = form.name.clone();
        p.description = form.description.clone();
        if let Some(cfg) = new_config.clone() {
            p.config = cfg;
        }
    });

    match updated {
        Some(p) => redirect(&state, &sid, &mut sess, &format!("/projects/{}/", p.id)),
        None => redirect(&state, &sid, &mut sess, "/projects/"),
    }
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct EditForm {
    pub name: String,
    pub description: String,
    pub json_data: String,
    pub csrfmiddlewaretoken: String,
}

// -------------------------------------------------- GET /projects/{id}/duplicate/

pub async fn duplicate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let project = match owned_project(&state, &sid, &mut sess, &id) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let now = now_iso();
    state.projects.insert(Project {
        id: String::new(),
        name: format!("{} (копия)", project.name),
        created_at: now.clone(),
        updated_at: now,
        ..project
    });
    redirect(&state, &sid, &mut sess, "/projects/")
}

// ------------------------------------------------------- GET /projects/{id}/delete/

pub async fn delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if owned_project(&state, &sid, &mut sess, &id).is_err() {
        return redirect(&state, &sid, &mut sess, "/projects/");
    }
    // Django: сначала файлы (shutil.rmtree), потом запись из MongoDB.
    remove_project_dir(&state.media_dir, &id);
    state.projects.delete(&id);
    redirect(&state, &sid, &mut sess, "/projects/")
}


// ------------------------------------------------------ POST /projects/{id}/upload/

/// Загрузка файла в проект (`upload_file`).
///
/// Отклонение от Django: оригинальный view всегда возвращал JSON, из-за чего
/// обычная HTML-форма показывала бы сырые JSON — здесь браузерные POST
/// редиректим обратно на страницу проекта, а XHR получают JSON как раньше.
pub async fn upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    mut multipart: axum::extract::Multipart,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if owned_project(&state, &sid, &mut sess, &id).is_err() {
        return redirect(&state, &sid, &mut sess, "/projects/");
    }

    let mut token = String::new();
    let mut entry = None;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(err) => {
                flash(&mut sess, "error", format!("Ошибка чтения формы: {err}"));
                return redirect(&state, &sid, &mut sess, &format!("/projects/{id}/"));
            }
        };
        let name = field.name().unwrap_or("").to_string();
        if name == "file" || name == "files" {
            let ctype = field
                .content_type()
                .map(str::to_string)
                .unwrap_or_else(|| "application/octet-stream".into());
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "file".into());
            match field.bytes().await {
                Ok(bytes) => match save_project_file(&state.media_dir, &id, &filename, &ctype, &bytes)
                {
                    Ok(f) => entry = Some(f),
                    Err(err) => {
                        flash(&mut sess, "error", format!("Не удалось сохранить {filename}: {err}"));
                        return redirect(&state, &sid, &mut sess, &format!("/projects/{id}/"));
                    }
                },
                Err(err) => {
                    flash(&mut sess, "error", format!("Не удалось прочитать файл: {err}"));
                    return redirect(&state, &sid, &mut sess, &format!("/projects/{id}/"));
                }
            }
        } else {
            let text = field.text().await.unwrap_or_default();
            if name == "csrfmiddlewaretoken" {
                token = text;
            }
        }
    }

    if !crate::routes::users::csrf_ok(&sess, &token) {
        return csrf_failure();
    }

    let Some(file) = entry else {
        flash(&mut sess, "error", "Файл не получен.");
        return redirect(&state, &sid, &mut sess, &format!("/projects/{id}/"));
    };

    state
        .projects
        .update(&id, |p| p.files.push(file.clone()));

    let wants_html = headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/html"));
    if wants_html {
        redirect(&state, &sid, &mut sess, &format!("/projects/{id}/"))
    } else {
        state.sessions.save(&sid, sess);
        (
            [(axum::http::header::SET_COOKIE, crate::session::set_cookie_header(&sid))],
            axum::Json(serde_json::json!({ "success": true, "file": file })),
        )
            .into_response()
    }
}


// ------------------------------------- GET /projects/{id}/download/{filename}/

/// Скачивание файла проекта (`download_file`).
pub async fn download(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, filename)): Path<(String, String)>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    if let Err(resp) = owned_project(&state, &sid, &mut sess, &id) {
        return resp;
    }

    let safe = sanitize_filename(&filename);
    let path = state.media_dir.join("projects").join(&id).join(&safe);
    match std::fs::read(&path) {
        Ok(bytes) => {
            let ctype = guess_content_type(&safe);
            (
                [
                    (CONTENT_TYPE, ctype.to_string()),
                    (
                        CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{safe}\""),
                    ),
                ],
                bytes,
            )
                .into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "Файл не найден").into_response(),
    }
}

/// Мини-аналог `mimetypes.guess_type` для хранимых файлов.
fn guess_content_type(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".json") {
        "application/json"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

// -------------------------------------------- GET /projects/{id}/export/json/

/// Экспорт проекта в JSON (`export_project_json`).
pub async fn export_json(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (sid, mut sess, _) = state.sessions.begin(&headers);
    let project = match owned_project(&state, &sid, &mut sess, &id) {
        Ok(p) => p,
        Err(resp) => return resp,
    };

    let export = serde_json::json!({
        "name": project.name,
        "description": project.description,
        "created_at": project.created_at,
        "updated_at": project.updated_at,
        "config": project.config,
        "results": project.results,
        "files": project.files,
    });
    let body = serde_json::to_string_pretty(&export).unwrap_or_else(|_| "{}".into());
    (
        [
            (CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"project_{id}.json\""),
            ),
        ],
        body,
    )
        .into_response()
}

// ----------------------------------------------- POST /projects/save-test/

/// `save_project` (тестовая вставка) — оставлен для паритета с Django-URL.
pub async fn save_test(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (sid, sess, _) = state.sessions.begin(&headers);
    let user_id = match require_user(&state, sess.user_id.as_deref()) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let now = now_iso();
    let project = state.projects.insert(Project {
        id: String::new(),
        user_id,
        name: "Test project".into(),
        description: "Это тестовый проект".into(),
        created_at: now.clone(),
        updated_at: now,
        config: json!({ "param": 123, "algorithm": "quantum" }),
        results: json!({ "status": "completed" }),
        files: vec![],
    });
    state.sessions.save(&sid, sess);
    axum::Json(json!({
        "status": "saved",
        "id": project.id,
        "message": "Тестовый проект создан",
    }))
    .into_response()
}

