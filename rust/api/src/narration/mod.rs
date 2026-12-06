//! Owner-only narration is an account API, never a public audio/static route.
//! Canonical text, rights, settings, allowance and cache reads are server owned.
mod cache;
mod catalog;
mod chapter_audio;
mod jobs;
mod mp3;
mod provider;
mod published;
mod storage;
#[cfg(test)]
mod test_inputs;
#[cfg(test)]
mod tests;

use super::{
    auth::blocking, browser_write, caller, error, json_body, private, with_cookie, Accounts,
};
use axum::{
    extract::{Path as UrlPath, Request, State},
    http::{HeaderMap, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use cache::{clip_id, hash, Cache, Descriptor, Limits};
use cross_canon_core::Library;
use provider::{ProviderConfig, SpeechSettings};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Debug)]
pub(super) struct Failure {
    status: StatusCode,
    message: &'static str,
    code: &'static str,
}
impl Failure {
    fn unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "service_unavailable",
            message: "AI narration is temporarily unavailable.",
        }
    }
    fn missing() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "source_changed",
            message: "Narration unit unavailable. Start AI narration again.",
        }
    }
    fn capacity() -> Self {
        Self {
            status: StatusCode::INSUFFICIENT_STORAGE,
            code: "storage_full",
            message: "AI narration storage is full. Existing narration can still play.",
        }
    }
    fn budget() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "character_budget",
            message: "The daily AI narration allowance is used. Saved narration can still play.",
        }
    }
    fn busy() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "busy",
            message: "AI narration is busy. Try again shortly.",
        }
    }
    fn from_provider(error: provider::ProviderError) -> Self {
        Self {
            code: error.failure_code(),
            ..Self::provider()
        }
    }
    fn provider() -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            code: "provider_rejected",
            message: "AI reading could not be verified. Tap Play to retry.",
        }
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let mut response = error(self.status, self.message);
        if self.status == StatusCode::TOO_MANY_REQUESTS {
            response
                .headers_mut()
                .insert("retry-after", "30".parse().unwrap());
        }
        response
    }
}
struct Service {
    storage: Option<storage::Storage>,
    published: Option<Arc<published::Published>>,
    owners: HashSet<String>,
    cache: Arc<Cache>,
    settings: SpeechSettings,
    provider: Arc<ProviderConfig>,
    resolution_slots: Arc<tokio::sync::Semaphore>,
    jobs: Arc<jobs::Jobs>,
}
impl Service {
    fn from_env(
        root: &Path,
        published: Option<Arc<published::Published>>,
    ) -> anyhow::Result<Option<Arc<Self>>> {
        let Some(key) = configured_provider_key(|name| std::env::var(name).ok())? else {
            return Ok(None);
        };
        let owners = std::env::var("CROSS_CANON_NARRATION_OWNER_EMAILS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect::<HashSet<_>>();
        anyhow::ensure!(
            !owners.is_empty()
                && owners.len() <= 4
                && owners.iter().all(|s| s.len() <= 320 && s.contains('@')),
            "Missing private narration owner configuration"
        );
        let path = PathBuf::from(
            std::env::var_os("CROSS_CANON_NARRATION_CACHE_DIR")
                .ok_or_else(|| anyhow::anyhow!("Missing private narration cache directory"))?,
        );
        anyhow::ensure!(
            path.is_absolute()
                && !path.starts_with(root.join("public"))
                && !path.starts_with(root.join("web"))
                && !path.starts_with(root.join("scripture-cache")),
            "Narration cache must be private"
        );
        let cache = Cache::open_mp3(
            path,
            Limits {
                daily_characters: setting(
                    "CROSS_CANON_NARRATION_DAILY_CHARACTERS",
                    0,
                    0,
                    1_000_000,
                )?,
                max_disk_bytes: setting(
                    "CROSS_CANON_NARRATION_CACHE_BYTES",
                    512 * 1024 * 1024,
                    cache::MAX_CLIP_BYTES * 2,
                    8 * 1024 * 1024 * 1024,
                )?,
                concurrency: setting("CROSS_CANON_NARRATION_CONCURRENCY", 1, 1, 2)? as usize,
            },
        )?;
        let mut settings = SpeechSettings::default();
        if let Ok(voice) = std::env::var("CROSS_CANON_NARRATION_VOICE") {
            settings.voice = voice;
        }
        if let Ok(speed) = std::env::var("CROSS_CANON_NARRATION_SPEED") {
            settings.speed = speed.parse()?;
        }
        anyhow::ensure!(settings.valid(), "Unsupported narration settings");
        Ok(Some(Arc::new(Self {
            published,
            storage: Some(storage::Storage::configured()?),
            owners,
            jobs: jobs::Jobs::open(cache.clone())
                .map_err(|_| anyhow::anyhow!("Narration jobs unavailable"))?,
            cache,
            settings,
            provider: Arc::new(ProviderConfig::openai(key)),
            resolution_slots: Arc::new(tokio::sync::Semaphore::new(2)),
        })))
    }
}

/// Credentials stay inside the server process. Sharing the existing embedding
/// credential requires its own exact opt-in; merely enabling narration must
/// never fall back to it. A dedicated narration credential always wins.
/// Keep this pure so tests need not mutate the process's private environment.
fn configured_provider_key(
    mut variable: impl FnMut(&str) -> Option<String>,
) -> anyhow::Result<Option<String>> {
    if variable("CROSS_CANON_NARRATION_ENABLED").as_deref() != Some("1") {
        return Ok(None);
    }
    if let Some(key) = variable("CROSS_CANON_NARRATION_API_KEY").filter(|key| !key.is_empty()) {
        return Ok(Some(key));
    }
    if variable("CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY").as_deref() == Some("1") {
        if let Some(key) = variable("OPENAI_API_KEY").filter(|key| !key.is_empty()) {
            return Ok(Some(key));
        }
    }
    anyhow::bail!("Missing narration provider configuration")
}

fn setting(name: &str, default: u64, min: u64, max: u64) -> anyhow::Result<u64> {
    let value = match std::env::var(name) {
        Ok(v) => v.parse::<u64>()?,
        Err(std::env::VarError::NotPresent) => default,
        Err(e) => return Err(e.into()),
    };
    anyhow::ensure!((min..=max).contains(&value), "Invalid narration limit");
    Ok(value)
}
struct Routes {
    accounts: Arc<Accounts>,
    root: PathBuf,
    library: Arc<Library>,
    service: Option<Arc<Service>>,
}
pub(super) fn router(accounts: Arc<Accounts>, root: PathBuf, library: Arc<Library>) -> Router {
    let published = published::Published::open()
        .map(Arc::new)
        .map_err(|e| tracing::error!("Could not open published recordings: {e}"))
        .ok();
    let public = published.clone().map(|p| p.router()).unwrap_or_default();
    let service = match Service::from_env(&root, published) {
        Ok(s) => s,
        Err(_) => {
            tracing::error!("AI narration configuration unavailable; feature disabled");
            None
        }
    };
    routes(Arc::new(Routes {
        accounts,
        root,
        library,
        service,
    }))
    .merge(public)
}
fn routes(state: Arc<Routes>) -> Router {
    Router::new()
        .route("/api/narration/capabilities", get(capabilities))
        .route("/api/narration/plan", post(plan))
        .route("/api/narration/audio/{id}", get(audio))
        .route("/api/narration/saved/{id}", get(saved_audio))
        .route("/api/narration/jobs/{id}", get(job_status))
        .route("/api/narration/jobs/{id}/start", post(job_start))
        .route("/api/narration/jobs/{id}/cancel", post(job_cancel))
        .route("/api/narration/chapter/{id}", get(chapter_audio_response))
        .layer(middleware::from_fn(private))
        .with_state(state)
}
async fn owner(
    state: &Routes,
    headers: &HeaderMap,
    write: bool,
) -> Result<(String, Option<String>), Response> {
    if headers
        .get("sec-fetch-site")
        .and_then(|s| s.to_str().ok())
        .is_some_and(|s| s != "same-origin" && s != "none")
    {
        return Err(error(StatusCode::FORBIDDEN, "Invalid narration origin."));
    }
    let service = state.service.as_ref().ok_or_else(|| {
        error(
            StatusCode::FORBIDDEN,
            "AI narration is unavailable for this account.",
        )
    })?;
    let auth = state.accounts.require()?;
    if write {
        browser_write(&auth, headers)?;
    }
    let caller = caller(&auth, headers).await?;
    let user = caller
        .user
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Sign in to use AI narration."))?;
    if !service.owners.contains(&user.email.to_lowercase()) {
        return Err(error(
            StatusCode::FORBIDDEN,
            "AI narration is unavailable for this account.",
        ));
    }
    // Existing authenticated browser/native identity, plus verified provider
    // linkage. A client email/flag and an unverified legacy row grant nothing.
    let id = user.id.clone();
    let verified=blocking(&auth,move |a|a.store.with_connection(|db|Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM user WHERE id=? AND emailVerified=1 AND EXISTS(SELECT 1 FROM account WHERE userId=user.id AND providerId='google'))",[id],|r|r.get::<_,bool>(0))?))).await.map_err(|_|Failure::unavailable().into_response())?;
    if !verified {
        return Err(error(
            StatusCode::FORBIDDEN,
            "A verified account is required for AI narration.",
        ));
    }
    Ok((user.id, caller.renewed))
}
async fn capabilities(State(state): State<Arc<Routes>>, headers: HeaderMap) -> Response {
    match owner(&state, &headers, false).await {
        Ok((_, cookie)) => with_cookie(Json(json!({"enabled":true})).into_response(), cookie),
        Err(_) => Json(json!({"enabled":false})).into_response(),
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanRequest {
    chapter_id: String,
    version: String,
}
async fn plan(State(state): State<Arc<Routes>>, request: Request) -> Result<Response, Response> {
    let (owner, cookie) = owner(&state, request.headers(), true).await?;
    let request: PlanRequest =
        serde_json::from_value(json_body(request, 2048).await?).map_err(|_| {
            error(
                StatusCode::BAD_REQUEST,
                "Choose a canonical chapter and text version.",
            )
        })?;
    if request.chapter_id.len() > 240 || request.version.len() > 24 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Invalid narration selection.",
        ));
    }
    let service = state.service.as_ref().unwrap().clone();
    let slot = service
        .resolution_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| Failure::busy().into_response())?;
    let root = state.root.clone();
    let library = state.library.clone();
    let (resolved, slot) = tokio::task::spawn_blocking(move || {
        let resolved = catalog::resolve(&root, &library, &request.chapter_id, &request.version);
        // Return the permit to the header-inspection task. If the HTTP caller
        // disappears, the blocking task still owns it until its work finishes.
        (resolved, slot)
    })
    .await
    .map_err(|_| Failure::unavailable().into_response())?;
    let resolved = resolved.map_err(|_| {
        error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "AI narration is not available for this text edition or its rights are not supported.",
        )
    })?;
    let account = hash(owner.as_bytes());
    let descriptors = resolved
        .units
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let id = clip_id(
                &account,
                &resolved.chapter_id,
                &resolved.version,
                i,
                &resolved.edition_identity,
                text,
                &service.settings,
            );
            (
                id,
                Descriptor {
                    account: account.clone(),
                    chapter: resolved.chapter_id.clone(),
                    version: resolved.version.clone(),
                    unit: i,
                },
            )
        })
        .collect::<Vec<_>>();
    // Hold the resolution permit through bounded header inspection. Even the
    // largest allowed chapter reads at most 8,192 canonical 44-byte headers,
    // never entire audio files, and stops at the first missing/invalid unit.
    let prefix_cache = service.cache.clone();
    let prefix_ids = descriptors
        .iter()
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    let prefix_title = resolved.title.clone();
    let saved_prefix = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let mut prefix = Vec::new();
        for (i, id) in prefix_ids.iter().take(catalog::MAX_CHAPTER_UNITS).enumerate() {
            let Some(metadata) = prefix_cache.unit_path(id).ok()
                .and_then(|path| chapter_audio::inspect_part(&path).ok())
                .filter(|metadata| metadata.bytes <= cache::MAX_CLIP_BYTES)
            else { break; };
            prefix.push(json!({"id":id,"url":format!("/api/narration/saved/{id}"),"title":format!("{prefix_title} · {} of {}",i+1,prefix_ids.len()),"bytes":metadata.bytes,"durationSeconds":metadata.samples as f64/24_000.0}));
        }
        prefix
    }).await.map_err(|_| Failure::unavailable().into_response())?;
    service
        .cache
        .describe(&descriptors)
        .map_err(IntoResponse::into_response)?;
    let job = service
        .jobs
        .describe(
            &account,
            &resolved,
            descriptors.iter().map(|(id, _)| id.clone()).collect(),
        )
        .map_err(IntoResponse::into_response)?;
    let following_state = state.clone();
    let current = job.clone();
    let following =
        tokio::task::spawn_blocking(move || following_chapters(&following_state, &current))
            .await
            .map_err(|_| Failure::unavailable().into_response())?
            .map_err(IntoResponse::into_response)?;
    let units=descriptors.iter().enumerate().map(|(i,(id,_))|json!({"id":id,"url":format!("/api/narration/audio/{id}"),"title":format!("{} · {} of {}",resolved.title,i+1,descriptors.len())})).collect::<Vec<_>>();
    Ok(with_cookie(
        Json(json!({"chapterId":resolved.chapter_id,"version":resolved.version,"units":units,"savedPrefix":saved_prefix,"followingChapters":following,"job":{"id":job.id,"startUrl":format!("/api/narration/jobs/{}/start",job.id),"cancelUrl":format!("/api/narration/jobs/{}/cancel",job.id),"statusUrl":format!("/api/narration/jobs/{}",job.id)},"completedChapter":service.jobs.completed(&job)}))
            .into_response(),
        cookie,
    ))
}
/// Queue only contiguous saved chapters of this work and edition. A boundary
/// never reserves synthesis allowance or creates a job for the next chapter.
fn following_chapters(
    state: &Routes,
    current: &jobs::Record,
) -> Result<Vec<serde_json::Value>, Failure> {
    let service = state.service.as_ref().ok_or_else(Failure::unavailable)?;
    let (book, _) = state
        .library
        .chapter(&current.chapter)
        .ok_or_else(Failure::missing)?;
    let mut saved = std::collections::HashMap::new();
    for (_, record) in service.cache.job_all()? {
        let r: jobs::Record = serde_json::from_str(&record).map_err(|_| Failure::unavailable())?;
        if r.state == "complete" && r.account == current.account && r.version == current.version {
            saved
                .entry(r.chapter.clone())
                .or_insert_with(std::collections::HashMap::new)
                .insert(r.id.clone(), r);
        }
    }
    let mut following = Vec::new();
    for chapter in book
        .chapters
        .iter()
        .skip_while(|c| c.id != current.chapter)
        .skip(1)
    {
        let Some(candidates) = saved.get(&chapter.id) else {
            break;
        };
        let Ok(resolved) =
            catalog::resolve(&state.root, &state.library, &chapter.id, &current.version)
        else {
            break;
        };
        let ids = resolved
            .units
            .iter()
            .enumerate()
            .map(|(i, text)| {
                clip_id(
                    &current.account,
                    &resolved.chapter_id,
                    &resolved.version,
                    i,
                    &resolved.edition_identity,
                    text,
                    &service.settings,
                )
            })
            .collect::<Vec<_>>();
        let id = jobs::Jobs::identity(&current.account, &resolved, &ids);
        let Some(mut unit) = candidates.get(&id).and_then(|r| service.jobs.completed(r)) else {
            break;
        };
        unit["chapterId"] = json!(chapter.id);
        following.push(unit);
    }
    Ok(following)
}
impl Routes {
    async fn publish_audio(&self, chapter: &str, path: &Path) -> Result<Option<String>, Failure> {
        let Some(store) = self.service.as_ref().and_then(|s| s.storage.as_ref()) else {
            return Ok(None);
        };
        let (book, _) = self.library.chapter(chapter).ok_or_else(Failure::missing)?;
        store.publish(&book.title, path).await.map(Some)
    }
    async fn media_redirect(
        &self,
        chapter: &str,
        path: &Path,
        method: &axum::http::Method,
    ) -> Result<Option<Response>, Response> {
        let key = self
            .publish_audio(chapter, path)
            .await
            .map_err(IntoResponse::into_response)?;
        Ok(key.map(|k| {
            self.service
                .as_ref()
                .unwrap()
                .storage
                .as_ref()
                .unwrap()
                .redirect(&k, method)
        }))
    }
}
async fn audio(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    method: axum::http::Method,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let (owner, cookie) = owner(&state, &headers, false).await?;
    let service = state.service.as_ref().unwrap().clone();
    let (chapter_id, text) = current_unit(&state, &service, &id, &hash(owner.as_bytes())).await?;
    let path = service
        .cache
        .unit_path(&id)
        .map_err(IntoResponse::into_response)?;
    if service.storage.is_some() && chapter_audio::inspect_part(&path).is_ok() {
        if let Some(response) = state.media_redirect(&chapter_id, &path, &method).await? {
            return Ok(with_cookie(response, cookie));
        }
    }
    let bytes = if let Some(bytes) = service
        .jobs
        .managed_clip(&id)
        .await
        .map_err(IntoResponse::into_response)?
    {
        bytes
    } else {
        service
            .cache
            .clip(
                id.clone(),
                text.clone(),
                service.settings.clone(),
                service.provider.clone(),
            )
            .await
            .map_err(IntoResponse::into_response)?
    };
    if let Some(response) = state.media_redirect(&chapter_id, &path, &method).await? {
        return Ok(with_cookie(response, cookie));
    }
    Ok(with_cookie(
        (
            [("content-type", "audio/wav"), ("accept-ranges", "none")],
            bytes.as_ref().clone(),
        )
            .into_response(),
        cookie,
    ))
}

/// Both paid and saved-only routes revalidate the same current canonical input.
/// A persisted descriptor alone never authorizes an older edition or voice.
async fn current_unit(
    state: &Routes,
    service: &Service,
    id: &str,
    account: &str,
) -> Result<(String, String), Response> {
    let slot = service
        .resolution_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| Failure::busy().into_response())?;
    let descriptor = service
        .cache
        .descriptor(&id)
        .map_err(IntoResponse::into_response)?;
    if descriptor.account != account {
        return Err(Failure::missing().into_response());
    }
    let root = state.root.clone();
    let library = state.library.clone();
    let resolved = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        catalog::resolve(&root, &library, &descriptor.chapter, &descriptor.version)
            .map(|c| (c, descriptor.unit))
    })
    .await
    .map_err(|_| Failure::unavailable().into_response())?
    .map_err(|_| Failure::missing().into_response())?;
    let (chapter, index) = resolved;
    let text = chapter
        .units
        .get(index)
        .ok_or_else(|| Failure::missing().into_response())?;
    if clip_id(
        account,
        &chapter.chapter_id,
        &chapter.version,
        index,
        &chapter.edition_identity,
        text,
        &service.settings,
    ) != id
    {
        return Err(Failure::missing().into_response());
    }
    Ok((chapter.chapter_id, text.clone()))
}

fn saved_missing() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error":"Saved AI narration is unavailable.","code":"saved_audio_missing"})),
    )
        .into_response()
}

/// This route cannot call the provider, resume a job, or reserve allowance.
async fn saved_audio(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    method: axum::http::Method,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let (owner, cookie) = owner(&state, &headers, false).await?;
    let service = state.service.as_ref().unwrap();
    let (chapter, _) = current_unit(&state, service, &id, &hash(owner.as_bytes())).await?;
    let path = service.cache.unit_path(&id).map_err(|_| saved_missing())?;
    let metadata = chapter_audio::inspect_part(&path)
        .ok()
        .filter(|metadata| metadata.bytes <= cache::MAX_CLIP_BYTES)
        .ok_or_else(saved_missing)?;
    if let Some(response) = state.media_redirect(&chapter, &path, &method).await? {
        return Ok(with_cookie(response, cookie));
    }
    ranged_audio_file(path, metadata, &headers, cookie, saved_missing).await
}

async fn resolve_selection(
    state: &Routes,
    chapter: &str,
    version: &str,
) -> Result<catalog::ResolvedChapter, Failure> {
    let service = state.service.as_ref().ok_or_else(Failure::unavailable)?;
    let slot = service
        .resolution_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| Failure::busy())?;
    let root = state.root.clone();
    let library = state.library.clone();
    let chapter = chapter.to_owned();
    let version = version.to_owned();
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        catalog::resolve(&root, &library, &chapter, &version).map_err(|_| Failure::missing())
    })
    .await
    .map_err(|_| Failure::unavailable())?
}
async fn job_owner_valid(state: &Routes, user: &str, headers: &HeaderMap) -> Result<(), Failure> {
    let (current, _) = owner(state, headers, false)
        .await
        .map_err(|_| Failure::missing())?;
    if current != user {
        return Err(Failure::missing());
    }
    Ok(())
}
async fn authorized_job(
    state: &Routes,
    headers: &HeaderMap,
    id: &str,
    write: bool,
) -> Result<(String, Option<String>, jobs::Record), Response> {
    let (user, cookie) = owner(state, headers, write).await?;
    let service = state.service.as_ref().unwrap();
    let r = service
        .jobs
        .get(id)
        .map_err(IntoResponse::into_response)?
        .ok_or_else(|| Failure::missing().into_response())?;
    if r.account != hash(user.as_bytes()) {
        return Err(Failure::missing().into_response());
    }
    let chapter = resolve_selection(state, &r.chapter, &r.version)
        .await
        .map_err(IntoResponse::into_response)?;
    let units = chapter
        .units
        .iter()
        .enumerate()
        .map(|(i, text)| {
            clip_id(
                &r.account,
                &chapter.chapter_id,
                &chapter.version,
                i,
                &chapter.edition_identity,
                text,
                &service.settings,
            )
        })
        .collect::<Vec<_>>();
    if jobs::Jobs::identity(&r.account, &chapter, &units) != id {
        return Err(Failure::missing().into_response());
    }
    Ok((user, cookie, r))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JobIntent {
    intent: String,
}
async fn job_mutation(
    state: Arc<Routes>,
    id: String,
    request: Request,
    cancel: bool,
) -> Result<Response, Response> {
    let (user, cookie, r) = authorized_job(&state, request.headers(), &id, true).await?;
    let auth_headers = request.headers().clone();
    let input: JobIntent = serde_json::from_value(json_body(request, 256).await?)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Invalid narration request."))?;
    if input.intent.len() != 32
        || !input
            .intent
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid narration request."));
    }
    let service = state.service.as_ref().unwrap().clone();
    if cancel {
        service.jobs.cancel(&id, &input.intent)
    } else {
        service
            .jobs
            .start(r, input.intent, state.clone(), user, auth_headers)
    }
    .map_err(IntoResponse::into_response)?;
    let r = service
        .jobs
        .get(&id)
        .map_err(IntoResponse::into_response)?
        .ok_or_else(|| Failure::missing().into_response())?;
    Ok(with_cookie(
        Json(service.jobs.status(&r)).into_response(),
        cookie,
    ))
}
async fn job_start(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    request: Request,
) -> Result<Response, Response> {
    job_mutation(state, id, request, false).await
}
async fn job_cancel(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    request: Request,
) -> Result<Response, Response> {
    job_mutation(state, id, request, true).await
}
async fn job_status(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let (_, cookie, r) = authorized_job(&state, &headers, &id, false).await?;
    Ok(with_cookie(
        Json(state.service.as_ref().unwrap().jobs.status(&r)).into_response(),
        cookie,
    ))
}
async fn chapter_audio_response(
    State(state): State<Arc<Routes>>,
    UrlPath(id): UrlPath<String>,
    method: axum::http::Method,
    headers: HeaderMap,
) -> Result<Response, Response> {
    let (_, cookie, r) = authorized_job(&state, &headers, &id, false).await?;
    let service = state.service.as_ref().unwrap();
    if service.jobs.completed(&r).is_none() {
        return Err(Failure::missing().into_response());
    }
    let path = service
        .cache
        .chapter_path(&id)
        .map_err(IntoResponse::into_response)?;
    let metadata =
        chapter_audio::inspect_part(&path).map_err(|_| Failure::missing().into_response())?;
    if let Some(response) = state.media_redirect(&r.chapter, &path, &method).await? {
        return Ok(with_cookie(response, cookie));
    }
    ranged_audio_file(path, metadata, &headers, cookie, || {
        Failure::missing().into_response()
    })
    .await
}

/// One bounded-memory Range/HEAD implementation for private saved WAV files.
async fn ranged_audio_file(
    path: PathBuf,
    metadata: chapter_audio::AudioMetadata,
    headers: &HeaderMap,
    cookie: Option<String>,
    missing: fn() -> Response,
) -> Result<Response, Response> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let range = headers.get("range").map(|v| v.to_str().unwrap_or(""));
    let selection = audio_range(range, metadata.bytes);
    let Some((start, end, partial)) = selection else {
        return Ok((
            StatusCode::RANGE_NOT_SATISFIABLE,
            [("content-range", format!("bytes */{}", metadata.bytes))],
        )
            .into_response());
    };
    let mut file = tokio::fs::File::open(path).await.map_err(|_| missing())?;
    file.seek(std::io::SeekFrom::Start(start))
        .await
        .map_err(|_| Failure::unavailable().into_response())?;
    let stream =
        futures_util::stream::try_unfold((file, end - start + 1), |(mut file, left)| async move {
            if left == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            let mut buffer = vec![0u8; left.min(64 * 1024) as usize];
            let count = file.read(&mut buffer).await?;
            if count == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Incomplete narration",
                ));
            }
            buffer.truncate(count);
            Ok(Some((buffer, (file, left - count as u64))))
        });
    let mut response = Response::new(axum::body::Body::from_stream(stream));
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let h = response.headers_mut();
    h.insert("content-type", "audio/wav".parse().unwrap());
    h.insert("accept-ranges", "bytes".parse().unwrap());
    h.insert(
        "content-length",
        (end - start + 1).to_string().parse().unwrap(),
    );
    if partial {
        h.insert(
            "content-range",
            format!("bytes {start}-{end}/{}", metadata.bytes)
                .parse()
                .unwrap(),
        );
    }
    Ok(with_cookie(response, cookie))
}
fn audio_range(range: Option<&str>, len: u64) -> Option<(u64, u64, bool)> {
    let Some(range) = range else {
        return Some((0, len.checked_sub(1)?, false));
    };
    let (a, b) = range.strip_prefix("bytes=")?.split_once('-')?;
    if a.is_empty() {
        let suffix = b.parse::<u64>().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some((len.saturating_sub(suffix), len.checked_sub(1)?, true));
    }
    let start = a.parse::<u64>().ok()?;
    let end = if b.is_empty() {
        len.checked_sub(1)?
    } else {
        b.parse::<u64>().ok()?.min(len.checked_sub(1)?)
    };
    if start > end || start >= len {
        return None;
    }
    Some((start, end, true))
}
