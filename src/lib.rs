//! Buffer API client for Laravel for Rust: user, profiles and schedules, pending and sent
//! updates, and creating, editing, sharing, deleting and shuffling posts.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::Value;

/// Package config, read from `BUFFER_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferConfig {
    /// `BUFFER_ACCESS_TOKEN`, sent as a bearer token.
    pub access_token: String,
    /// `BUFFER_BASE_URL`, default `https://api.bufferapp.com/1`.
    pub base_url: String,
}

impl Default for BufferConfig {
    fn default() -> Self {
        Self {
            access_token: String::new(),
            base_url: "https://api.bufferapp.com/1".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum BufferError {
    /// Buffer refused the call: its `error` (or `message`), the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Buffer request failed: {error}"),
        }
    }
}

impl std::error::Error for BufferError {}

pub type Result<T> = std::result::Result<T, BufferError>;

/// Paging for pending/sent updates; `None` fields aren't sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Page {
    pub page: Option<u32>,
    pub count: Option<u32>,
    /// Unix timestamp.
    pub since: Option<i64>,
}

/// A new post for [`Updates::create`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewUpdate {
    pub profile_ids: Vec<String>,
    pub text: String,
    /// ISO 8601 or Unix timestamp.
    pub scheduled_at: Option<String>,
    pub now: bool,
    pub top: bool,
    pub shorten: bool,
}

/// Buffer API client.
#[derive(Debug, Clone, Default)]
pub struct Buffer {
    config: BufferConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Buffer {
    #[must_use]
    pub fn new(config: BufferConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .token(&self.config.access_token)
            .accept_json();
        let response = request(pending).send().await.map_err(BufferError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["error"]
                .as_str()
                .or_else(|| body["message"].as_str())
                .map_or_else(
                    || format!("Buffer API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(BufferError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let query = query.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    /// POST a form body.
    pub async fn post(&self, path: &str, form: &[(&str, String)]) -> Result<Value> {
        let form = form.to_vec();
        self.send(|r| r.post(path).form(form)).await
    }

    /// `/info/configuration.json`.
    pub async fn info(&self) -> Result<Value> {
        self.get("/info/configuration.json", &[]).await
    }

    pub async fn user(&self) -> Result<Value> {
        self.get("/user.json", &[]).await
    }

    pub async fn deauthorize(&self) -> Result<Value> {
        self.post("/user/deauthorize.json", &[]).await
    }

    #[must_use]
    pub const fn profiles(&self) -> Profiles<'_> {
        Profiles(self)
    }

    #[must_use]
    pub const fn updates(&self) -> Updates<'_> {
        Updates(self)
    }
}

/// Social profiles.
pub struct Profiles<'a>(&'a Buffer);

#[allow(clippy::missing_errors_doc)]
impl Profiles<'_> {
    pub async fn list(&self) -> Result<Value> {
        self.0.get("/profiles.json", &[]).await
    }

    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0.get(&format!("/profiles/{id}.json"), &[]).await
    }

    pub async fn schedules(&self, id: &str) -> Result<Value> {
        self.0
            .get(&format!("/profiles/{id}/schedules.json"), &[])
            .await
    }
}

/// Posts ("updates").
pub struct Updates<'a>(&'a Buffer);

fn page_query(page: Page) -> Vec<(&'static str, String)> {
    [
        ("page", page.page.map(|v| v.to_string())),
        ("count", page.count.map(|v| v.to_string())),
        ("since", page.since.map(|v| v.to_string())),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k, v?)))
    .collect()
}

#[allow(clippy::missing_errors_doc)]
impl Updates<'_> {
    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0.get(&format!("/updates/{id}.json"), &[]).await
    }

    pub async fn pending(&self, profile_id: &str, page: Page) -> Result<Value> {
        self.0
            .get(
                &format!("/profiles/{profile_id}/updates/pending.json"),
                &page_query(page),
            )
            .await
    }

    pub async fn sent(&self, profile_id: &str, page: Page) -> Result<Value> {
        self.0
            .get(
                &format!("/profiles/{profile_id}/updates/sent.json"),
                &page_query(page),
            )
            .await
    }

    pub async fn create(&self, update: &NewUpdate) -> Result<Value> {
        let mut form: Vec<(&str, String)> = update
            .profile_ids
            .iter()
            .map(|id| ("profile_ids[]", id.clone()))
            .collect();
        form.push(("text", update.text.clone()));
        if let Some(at) = &update.scheduled_at {
            form.push(("scheduled_at", at.clone()));
        }
        for (key, on) in [
            ("now", update.now),
            ("top", update.top),
            ("shorten", update.shorten),
        ] {
            if on {
                form.push((key, "true".into()));
            }
        }
        self.0.post("/updates/create.json", &form).await
    }

    pub async fn update(&self, id: &str, text: &str, scheduled_at: Option<&str>) -> Result<Value> {
        let mut form = vec![("text", text.to_owned())];
        if let Some(at) = scheduled_at {
            form.push(("scheduled_at", at.to_owned()));
        }
        self.0
            .post(&format!("/updates/{id}/update.json"), &form)
            .await
    }

    /// Publish now.
    pub async fn share(&self, id: &str) -> Result<Value> {
        self.0.post(&format!("/updates/{id}/share.json"), &[]).await
    }

    pub async fn destroy(&self, id: &str) -> Result<Value> {
        self.0
            .post(&format!("/updates/{id}/destroy.json"), &[])
            .await
    }

    /// Shuffle a profile's queue.
    pub async fn shuffle(&self, profile_id: &str) -> Result<Value> {
        self.0
            .post(&format!("/profiles/{profile_id}/updates/shuffle.json"), &[])
            .await
    }
}

/// Reads `BUFFER_*` and registers a shared [`Buffer`] (`Inject<Buffer>`).
pub struct BufferServiceProvider;

impl ServiceProvider for BufferServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = BufferConfig::default();
        config.set(BufferConfig {
            access_token: env.get("BUFFER_ACCESS_TOKEN").unwrap_or_default(),
            base_url: env
                .get::<String>("BUFFER_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<BufferConfig>().clone();
        app.instance(Buffer::new(config));
    }
}
