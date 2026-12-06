//! Сессии: cookie + in-memory хранилище (Django `SessionMiddleware` + messages).
//!
//! Сессии переживают только жизнь процесса (как и капча/OAuth — не переносимы),
//! CSRF-токен и flash-сообщения живут здесь же.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use axum::http::HeaderMap;

use crate::store::new_token;

pub const SESSION_COOKIE: &str = "qsim_sid";

/// Flash-сообщение (аналог `django.contrib.messages`, тег → CSS-класс алерта).
#[derive(Clone, Debug)]
pub struct Flash {
    pub tag: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub user_id: Option<String>,
    pub csrf: String,
    pub messages: Vec<Flash>,
}

impl Session {
    fn new() -> Self {
        Self {
            user_id: None,
            csrf: new_token(),
            messages: Vec::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct SessionStore {
    inner: Arc<RwLock<HashMap<String, Session>>>,
}

impl SessionStore {
    /// Достаёт сессию по cookie либо создаёт новую (ещё не сохранённую).
    pub fn begin(&self, headers: &HeaderMap) -> (String, Session, bool) {
        let sid = cookie_value(headers, SESSION_COOKIE);
        match sid {
            Some(sid) => {
                let existing = self.inner.read().unwrap().get(&sid).cloned();
                match existing {
                    Some(sess) => (sid, sess, false),
                    None => {
                        let sess = Session::new();
                        (sid, sess, true)
                    }
                }
            }
            None => {
                let sid = new_token();
                (sid, Session::new(), true)
            }
        }
    }

    pub fn save(&self, sid: &str, session: Session) {
        self.inner.write().unwrap().insert(sid.to_string(), session);
    }

    pub fn clear(&self, sid: &str) {
        self.inner.write().unwrap().remove(sid);
    }

    /// Проверка CSRF-токена формы (Django `csrfmiddlewaretoken`).
    pub fn csrf_ok(session: &Session, submitted: Option<&str>) -> bool {
        submitted.is_some_and(|t| t == session.csrf)
    }
}

/// Простейший разбор cookie-заголовка (одно нужное имя).
fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?;
    raw.split(';').filter_map(|pair| {
        let pair = pair.trim();
        let (k, v) = pair.split_once('=')?;
        (k.trim() == name).then(|| v.trim().to_string())
    })
    .next()
}

/// Значение `Set-Cookie` для ответа.
pub fn set_cookie_header(sid: &str) -> String {
    format!("{SESSION_COOKIE}={sid}; Path=/; HttpOnly; SameSite=Lax")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begins_anonymous_without_cookie() {
        let store = SessionStore::default();
        let headers = HeaderMap::new();
        let (sid, sess, fresh) = store.begin(&headers);
        assert!(fresh);
        assert!(sess.user_id.is_none());
        assert_eq!(sess.csrf.len(), 64);
        assert!(!sid.is_empty());
    }

    #[test]
    fn roundtrips_session() {
        let store = SessionStore::default();
        let headers = HeaderMap::new();
        let (sid, mut sess, _) = store.begin(&headers);
        sess.user_id = Some("u1".into());
        store.save(&sid, sess);

        let mut with_cookie = HeaderMap::new();
        with_cookie.insert(
            axum::http::header::COOKIE,
            format!("{SESSION_COOKIE}={sid}; other=1").parse().unwrap(),
        );
        let (sid2, sess2, fresh) = store.begin(&with_cookie);
        assert_eq!(sid, sid2);
        assert!(!fresh);
        assert_eq!(sess2.user_id.as_deref(), Some("u1"));
        assert!(SessionStore::csrf_ok(&sess2, Some(&sess2.csrf)));
        assert!(!SessionStore::csrf_ok(&sess2, Some("bad")));
    }
}
