use super::super::auth::{self, now, Auth, Config};
use super::*;
use axum::{body::Body, http::Request as HttpRequest};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use tower::ServiceExt;

const ORIGIN: &str = "http://127.0.0.1:3005";

#[test]
fn provider_configuration_has_no_implicit_embedding_key_fallback() {
    let mut reads = Vec::new();
    let result = configured_provider_key(|name| {
        reads.push(name.to_owned());
        match name {
            "CROSS_CANON_NARRATION_ENABLED" => Some("1".into()),
            "OPENAI_API_KEY" => Some("local-embedding-credential-fixture".into()),
            _ => None,
        }
    });
    assert!(result.is_err());
    assert!(!reads.iter().any(|name| name == "OPENAI_API_KEY"));
    assert_eq!(
        result.unwrap_err().to_string(),
        "Missing narration provider configuration"
    );
}

#[test]
fn provider_configuration_shares_existing_key_only_with_exact_opt_in() {
    for opt_in in [None, Some("0"), Some("true"), Some("1")] {
        let mut reads = Vec::new();
        let result = configured_provider_key(|name| {
            reads.push(name.to_owned());
            match name {
                "CROSS_CANON_NARRATION_ENABLED" => Some("1".into()),
                "CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY" => opt_in.map(str::to_owned),
                "OPENAI_API_KEY" => Some("local-embedding-credential-fixture".into()),
                _ => None,
            }
        });
        if opt_in == Some("1") {
            assert_eq!(
                result.unwrap().as_deref(),
                Some("local-embedding-credential-fixture")
            );
        } else {
            assert!(result.is_err());
            assert!(!reads.iter().any(|name| name == "OPENAI_API_KEY"));
        }
    }
    assert!(
        configured_provider_key(|name| match name {
            "CROSS_CANON_NARRATION_ENABLED" | "CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY" =>
                Some("1".into()),
            _ => None,
        })
        .is_err(),
        "An opt-in without an existing credential still fails closed"
    );
}

#[test]
fn provider_configuration_dedicated_key_wins_without_reading_shared_key() {
    let mut reads = Vec::new();
    let result = configured_provider_key(|name| {
        reads.push(name.to_owned());
        match name {
            "CROSS_CANON_NARRATION_ENABLED" | "CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY" => {
                Some("1".into())
            }
            "CROSS_CANON_NARRATION_API_KEY" => Some("local-dedicated-credential-fixture".into()),
            "OPENAI_API_KEY" => Some("local-embedding-credential-fixture".into()),
            _ => None,
        }
    })
    .unwrap();
    assert_eq!(
        result.as_deref(),
        Some("local-dedicated-credential-fixture")
    );
    assert!(!reads.iter().any(|name| name == "OPENAI_API_KEY"));
    assert!(!reads
        .iter()
        .any(|name| name == "CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY"));
}

#[test]
fn provider_configuration_disabled_never_reads_any_credential_or_shared_opt_in() {
    for enabled in [None, Some("0"), Some("true")] {
        let mut reads = Vec::new();
        let result = configured_provider_key(|name| {
            reads.push(name.to_owned());
            match name {
                "CROSS_CANON_NARRATION_ENABLED" => enabled.map(str::to_owned),
                "CROSS_CANON_NARRATION_API_KEY" | "OPENAI_API_KEY" => {
                    Some("local-unused-credential-fixture".into())
                }
                "CROSS_CANON_NARRATION_USE_EMBEDDINGS_KEY" => Some("1".into()),
                _ => None,
            }
        })
        .unwrap();
        assert!(result.is_none());
        assert_eq!(reads, vec!["CROSS_CANON_NARRATION_ENABLED"]);
    }
}

struct Fixture {
    root: PathBuf,
    auth: Arc<Auth>,
    accounts: Arc<Accounts>,
    library: Arc<Library>,
    cookie: String,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "crosscanon-narration-http-{}",
            auth::nonce().unwrap()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let db = root.join("accounts.db");
        super::super::initialize(&db).unwrap();
        let auth = Arc::new(
            Auth::new(
                Config::new(ORIGIN, "test-client".into(), "test-only-secret".into()).unwrap(),
                &db,
            )
            .unwrap(),
        );
        let token = auth
            .sign_in(
                auth::Identity {
                    subject: "owner-subject".into(),
                    email: "owner@example.test".into(),
                    name: "Owner".into(),
                },
                now(),
            )
            .unwrap();
        let cookie = format!("{}={token}", auth.config.cookie_name("session"));
        let library:Library=serde_json::from_value(json!({"version":"test-web-v1","books":[{"id":"John","title":"John","corpus":"scripture","chapters":[{"id":"John:3","number":3,"title":"John 3","passageIds":["John:3:16"]}]}],"passages":[{"id":"John:3:16","corpus":"scripture","bookId":"John","book":"John","chapterId":"John:3","chapter":3,"reference":"John 3:16","text":"For God so loved the world.","originalText":"For God so loved the world.","verseStart":16,"verseEnd":16,"verses":[]}],"audio":{}})).unwrap();
        library
            .write_native(root.join("fixture-library.bin"))
            .unwrap();
        let library = Library::from_bytes(
            &root,
            &std::fs::read(root.join("fixture-library.bin")).unwrap(),
        )
        .unwrap();
        let accounts = Arc::new(Accounts {
            auth: Some(auth.clone()),
            configured: true,
            attempts: Default::default(),
        });
        Self {
            root,
            auth,
            accounts,
            library: Arc::new(library),
            cookie,
        }
    }
    fn with_on_prayer() -> Self {
        let mut f = Self::new();
        let repo = super::test_inputs::root();
        let index: Value = serde_json::from_slice(
            &std::fs::read(repo.join("public/church-fathers-preview/books.json")).unwrap(),
        )
        .unwrap();
        let mut work = index["books"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == "anf03:vi.iv")
            .unwrap()
            .clone();
        let chapter = work["chapters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == "anf03:vi.iv.i")
            .unwrap()
            .clone();
        work["chapters"] = json!([chapter]);
        let source =
            std::fs::read(repo.join("public/church-fathers-preview/chapters/anf03_vi.iv.i.json"))
                .unwrap();
        std::fs::create_dir_all(f.root.join("public/church-fathers-preview/chapters")).unwrap();
        std::fs::write(
            f.root.join("public/church-fathers-preview/books.json"),
            serde_json::to_vec(&json!({"books":[work]})).unwrap(),
        )
        .unwrap();
        std::fs::write(
            f.root
                .join("public/church-fathers-preview/chapters/anf03_vi.iv.i.json"),
            source,
        )
        .unwrap();
        let mut library = serde_json::to_value(f.library.as_ref()).unwrap();
        library["books"].as_array_mut().unwrap().push(json!({"id":"anf03:vi.iv","title":"On Prayer","corpus":"early-christian","author":"Tertullian","chapters":[{"id":"anf03:vi.iv.i","number":1,"title":"Chapter 1","passageIds":["on-prayer-fixture-identity"]}]}));
        library["passages"].as_array_mut().unwrap().push(json!({"id":"on-prayer-fixture-identity","corpus":"early-christian","bookId":"anf03:vi.iv","book":"On Prayer","chapterId":"anf03:vi.iv.i","chapter":1,"reference":"On Prayer 1","text":"Identity only; the server reads the real pinned chapter asset.","originalText":"Identity only; the server reads the real pinned chapter asset.","author":"Tertullian","verseStart":1,"verseEnd":12,"verses":[]}));
        let library: Library = serde_json::from_value(library).unwrap();
        library
            .write_native(f.root.join("fixture-library.bin"))
            .unwrap();
        f.library = Arc::new(
            Library::from_bytes(
                &f.root,
                &std::fs::read(f.root.join("fixture-library.bin")).unwrap(),
            )
            .unwrap(),
        );
        f
    }
    fn cache(&self) -> Arc<Cache> {
        self.cache_with_characters(20000)
    }
    fn cache_with_characters(&self, characters: u64) -> Arc<Cache> {
        Cache::open(
            self.root.join("cache"),
            Limits {
                daily_characters: characters,
                max_disk_bytes: 64 * 1024 * 1024,
                concurrency: 1,
            },
        )
        .unwrap()
    }
    fn reserved_usage(&self) -> (u64, u64) {
        rusqlite::Connection::open(self.root.join("cache/cache.sqlite"))
            .unwrap()
            .query_row(
                "SELECT COALESCE(SUM(attempts),0),COALESCE(SUM(characters),0) FROM allowance",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }
    fn app(&self, cache: Arc<Cache>, provider: ProviderConfig) -> Router {
        routes(Arc::new(Routes {
            accounts: self.accounts.clone(),
            root: self.root.clone(),
            library: self.library.clone(),
            service: Some(Arc::new(Service {
                storage: None,
                published: None,
                owners: HashSet::from(["owner@example.test".into()]),
                jobs: jobs::Jobs::open(cache.clone()).unwrap(),
                cache,
                settings: SpeechSettings::default(),
                provider: Arc::new(provider),
                resolution_slots: Arc::new(tokio::sync::Semaphore::new(2)),
            })),
        }))
    }
    fn token_for(&self, email: &str, subject: &str) -> String {
        let token = self
            .auth
            .sign_in(
                auth::Identity {
                    subject: subject.into(),
                    email: email.into(),
                    name: "Reader".into(),
                },
                now(),
            )
            .unwrap();
        format!("{}={token}", self.auth.config.cookie_name("session"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
async fn request(
    app: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut b = HttpRequest::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        b = b.header("cookie", cookie);
    }
    if method == "POST" {
        b = b
            .header("origin", ORIGIN)
            .header("content-type", "application/json");
    }
    app.clone()
        .oneshot(
            b.body(
                body.map(|v| Body::from(v.to_string()))
                    .unwrap_or_else(Body::empty),
            )
            .unwrap(),
        )
        .await
        .unwrap()
}
async fn data(response: Response) -> Value {
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}
async fn plan_url(app: &Router, cookie: &str) -> String {
    let response = request(
        app,
        "POST",
        "/api/narration/plan",
        Some(cookie),
        Some(json!({"chapterId":"John:3","version":"web"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let plan = data(response).await;
    assert_eq!(plan["units"].as_array().unwrap().len(), 1);
    plan["units"][0]["url"].as_str().unwrap().into()
}
async fn mock() -> (
    ProviderConfig,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    tokio::task::JoinHandle<()>,
) {
    mock_with_statuses(Vec::new()).await
}
// Even output_audio.done is not a successful terminal response. The mock can
// emit partial PCM plus audio.done before incomplete/cancelled response.done.
async fn mock_with_statuses(
    statuses: Vec<&'static str>,
) -> (
    ProviderConfig,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    tokio::task::JoinHandle<()>,
) {
    mock_with_capture(statuses, None).await
}
async fn mock_with_capture(
    statuses: Vec<&'static str>,
    submitted: Option<Arc<std::sync::Mutex<Vec<String>>>>,
) -> (
    ProviderConfig,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    tokio::task::JoinHandle<()>,
) {
    mock_with_transcripts(statuses, submitted, Vec::new()).await
}
async fn mock_with_transcripts(
    statuses: Vec<&'static str>,
    submitted: Option<Arc<std::sync::Mutex<Vec<String>>>>,
    transcripts: Vec<String>,
) -> (
    ProviderConfig,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    tokio::task::JoinHandle<()>,
) {
    let statuses = Arc::new(statuses);
    let transcripts = Arc::new(transcripts);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("ws://{}", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let fail = Arc::new(AtomicBool::new(false));
    let calls = count.clone();
    let failure = fail.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let calls = calls.clone();
            let failure = failure.clone();
            let statuses = statuses.clone();
            let transcripts = transcripts.clone();
            let submitted = submitted.clone();
            tokio::spawn(async move {
                let mut ws = accept_async(stream).await.unwrap();
                let attempt = calls.fetch_add(1, Ordering::SeqCst);
                let final_status = statuses.get(attempt).copied().unwrap_or("completed");
                ws.send(Message::Text(
                    json!({"type":"session.created","session":{"id":"local"}})
                        .to_string()
                        .into(),
                ))
                .await
                .unwrap();
                let update: Value =
                    serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap())
                        .unwrap();
                ws.send(Message::Text(
                    json!({"type":"session.updated","session":update["session"]})
                        .to_string()
                        .into(),
                ))
                .await
                .unwrap();
                let request: Value =
                    serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap())
                        .unwrap();
                let text = request["response"]["input"][0]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                if let Some(submitted) = submitted {
                    submitted.lock().unwrap().push(text.clone());
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                if failure.load(Ordering::SeqCst) {
                    let _ = ws
                        .send(Message::Text(
                            json!({"type":"error","error":{"message":"private provider detail"}})
                                .to_string()
                                .into(),
                        ))
                        .await;
                    return;
                }
                let transcript = transcripts.get(attempt).unwrap_or(&text);
                use base64::Engine;
                let samples = if final_status == "completed" {
                    2400
                } else {
                    120
                };
                let pcm = (0..samples)
                    .flat_map(|n| {
                        (((n as f64 * 440.0 * std::f64::consts::TAU / 24000.0).sin() * 2000.0)
                            as i16)
                            .to_le_bytes()
                    })
                    .collect::<Vec<_>>();
                let event = |kind: &str| json!({"type":kind,"response_id":"r","item_id":"i","output_index":0,"content_index":0});
                let mut audio = event("response.output_audio.delta");
                audio["delta"] = json!(base64::engine::general_purpose::STANDARD.encode(pcm));
                let mut delta = event("response.output_audio_transcript.delta");
                delta["delta"] = json!(transcript);
                let mut done = event("response.output_audio_transcript.done");
                done["transcript"] = json!(transcript);
                for e in [
                    json!({"type":"response.created","response":{"id":"r","status":"in_progress"}}),
                    audio,
                    delta,
                    event("response.output_audio.done"),
                    done,
                    json!({"type":"response.done","response":{"id":"r","status":final_status,"output":[{"id":"i","type":"message","status":"completed","role":"assistant","content":[{"type":"output_audio","transcript":transcript}]}],"usage":{"input_tokens":100,"output_tokens":50,"output_token_details":{"audio_tokens":45}}}}),
                ] {
                    if ws.send(Message::Text(e.to_string().into())).await.is_err() {
                        break;
                    }
                }
                let _ = ws.next().await;
                let _ = ws.close(None).await;
            });
        }
    });
    (ProviderConfig::loopback(endpoint), count, fail, task)
}

#[tokio::test]
async fn owner_auth_concurrent_misses_persistent_replay_and_private_reads() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider.clone());
    for cookie in [None, Some("invalid=cookie")] {
        assert_eq!(
            data(request(&app, "GET", "/api/narration/capabilities", cookie, None).await).await
                ["enabled"],
            false
        );
    }
    assert_eq!(
        data(
            request(
                &app,
                "GET",
                "/api/narration/capabilities",
                Some(&f.cookie),
                None
            )
            .await
        )
        .await["enabled"],
        true
    );
    let url = plan_url(&app, &f.cookie).await;
    assert_eq!(calls.load(Ordering::SeqCst), 0, "plan must not generate");
    let (a, b) = tokio::join!(
        request(&app, "GET", &url, Some(&f.cookie), None),
        request(&app, "GET", &url, Some(&f.cookie), None)
    );
    for r in [&a, &b] {
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()["cache-control"], "private, no-store");
        assert_eq!(r.headers()["content-type"], "audio/wav");
    }
    let a = a.into_body().collect().await.unwrap().to_bytes();
    let b = b.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(a, b);
    assert_eq!(&a[..4], b"RIFF");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let other = f.token_for("other@example.test", "other-subject");
    assert_eq!(
        request(&app, "GET", &url, Some(&other), None)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/narration/plan",
            Some(&other),
            Some(json!({"chapterId":"John:3","version":"web"}))
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    // Stop the entire provider and reopen persistent storage: replay still works.
    drop(app);
    drop(cache);
    task.abort();
    let restarted = f.app(f.cache(), provider);
    let replay = request(&restarted, "GET", &url, Some(&f.cookie), None).await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(replay.into_body().collect().await.unwrap().to_bytes(), a);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn failure_retry_budget_and_no_partial_cache() {
    let f = Fixture::new();
    let (provider, calls, fail, task) = mock().await;
    let unit_chars = catalog::resolve(&f.root, &f.library, "John:3", "web")
        .unwrap()
        .units[0]
        .chars()
        .count() as u64;
    let app = f.app(f.cache_with_characters(2 * unit_chars), provider);
    let url = plan_url(&app, &f.cookie).await;
    fail.store(true, Ordering::SeqCst);
    let failed = request(&app, "GET", &url, Some(&f.cookie), None).await;
    assert_eq!(failed.status(), StatusCode::BAD_GATEWAY);
    let error = data(failed).await.to_string();
    assert!(!error.contains("private provider detail"));
    assert!(std::fs::read_dir(f.root.join("cache")).unwrap().all(|e| !e
        .unwrap()
        .path()
        .extension()
        .is_some_and(|e| e == "partial" || e == "wav")));
    fail.store(false, Ordering::SeqCst);
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    task.abort();
}

#[tokio::test]
async fn unlimited_daily_characters_preserve_dedup_usage_and_free_restart_replay() {
    let f = Fixture::new();
    let unit_chars = catalog::resolve(&f.root, &f.library, "John:3", "web")
        .unwrap()
        .units[0]
        .chars()
        .count() as u64;
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache_with_characters(0);
    let app = f.app(cache.clone(), provider);
    let url = plan_url(&app, &f.cookie).await;
    // The old 5,000-character ceiling is already used. Both counters remain
    // intact as telemetry, and a disabled daily ceiling must not reject a miss.
    rusqlite::Connection::open(f.root.join("cache/cache.sqlite"))
        .unwrap()
        .execute(
            "INSERT INTO allowance VALUES (unixepoch()/86400,10,5000)",
            [],
        )
        .unwrap();
    let (first, concurrent) = tokio::join!(
        request(&app, "GET", &url, Some(&f.cookie), None),
        request(&app, "GET", &url, Some(&f.cookie), None)
    );
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(concurrent.status(), StatusCode::OK);
    let expected = first.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        concurrent.into_body().collect().await.unwrap().to_bytes(),
        expected
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.reserved_usage(), (11, 5000 + unit_chars));
    drop(app);
    drop(cache);
    task.abort();
    task.await.unwrap_err();
    let app = f.app(
        f.cache_with_characters(0),
        ProviderConfig::loopback("ws://127.0.0.1:1".into()),
    );
    let replay = request(&app, "GET", &url, Some(&f.cookie), None).await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(
        replay.into_body().collect().await.unwrap().to_bytes(),
        expected
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.reserved_usage(), (11, 5000 + unit_chars));
}

#[tokio::test]
async fn manual_failure_retries_have_no_attempt_cap_but_canonical_character_budget_still_binds() {
    let f = Fixture::new();
    let unit_chars = catalog::resolve(&f.root, &f.library, "John:3", "web")
        .unwrap()
        .units[0]
        .chars()
        .count() as u64;
    let (provider, calls, fail, task) = mock().await;
    let app = f.app(f.cache_with_characters(12 * unit_chars), provider);
    let url = plan_url(&app, &f.cookie).await;
    fail.store(true, Ordering::SeqCst);
    for n in 1..=12 {
        assert_eq!(
            request(&app, "GET", &url, Some(&f.cookie), None)
                .await
                .status(),
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(calls.load(Ordering::SeqCst), n);
        assert_eq!(f.reserved_usage(), (n as u64, n as u64 * unit_chars));
    }
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(
        calls.load(Ordering::SeqCst),
        12,
        "failures must not automatically retry"
    );
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(calls.load(Ordering::SeqCst), 12);
    assert_eq!(f.reserved_usage(), (12, 12 * unit_chars));
    assert!(std::fs::read_dir(f.root.join("cache"))
        .unwrap()
        .all(|entry| !entry
            .unwrap()
            .path()
            .extension()
            .is_some_and(|extension| extension == "wav" || extension == "partial")));
    task.abort();
}

#[tokio::test]
async fn unverified_identity_invalid_bearer_csrf_arbitrary_text_and_default_off_fail_closed() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let app = f.app(f.cache(), provider);
    let bad = HttpRequest::builder()
        .method("POST")
        .uri("/api/narration/plan")
        .header("content-type", "application/json")
        .header("cookie", &f.cookie)
        .body(Body::from(
            json!({"chapterId":"John:3","version":"web"}).to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(bad).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let bad = HttpRequest::builder()
        .uri("/api/narration/capabilities")
        .header("cookie", &f.cookie)
        .header("authorization", "Bearer invalid")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        data(app.clone().oneshot(bad).await.unwrap()).await["enabled"],
        false
    );
    assert_eq!(request(&app,"POST","/api/narration/plan",Some(&f.cookie),Some(json!({"chapterId":"John:3","version":"web","text":"User supplied text must not be accepted."}))).await.status(),StatusCode::BAD_REQUEST);
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/narration/plan",
            Some(&f.cookie),
            Some(json!({"chapterId":"John:3","version":"arbitrary"}))
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    f.auth
        .store
        .with_connection(|db| {
            db.execute("UPDATE user SET emailVerified=0", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        data(
            request(
                &app,
                "GET",
                "/api/narration/capabilities",
                Some(&f.cookie),
                None
            )
            .await
        )
        .await["enabled"],
        false
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let off = routes(Arc::new(Routes {
        accounts: f.accounts.clone(),
        root: f.root.clone(),
        library: f.library.clone(),
        service: None,
    }));
    assert_eq!(
        data(
            request(
                &off,
                "GET",
                "/api/narration/capabilities",
                Some(&f.cookie),
                None
            )
            .await
        )
        .await["enabled"],
        false
    );
    task.abort();
}

#[tokio::test]
async fn native_bearer_works_without_browser_origin_and_revocation_blocks_saved_audio() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let app = f.app(f.cache(), provider);
    let token = format!("ccn_{}", auth::nonce().unwrap());
    let token_hash = cache::hash(token.as_bytes());
    f.auth
        .store
        .with_connection(|db| {
            let user: String = db.query_row(
                "SELECT id FROM user WHERE email='owner@example.test'",
                [],
                |r| r.get(0),
            )?;
            db.execute(
                "INSERT INTO native_session (token_hash,user_id,expires_at) VALUES (?,?,?)",
                rusqlite::params![token_hash, user, now() + 60000],
            )?;
            Ok(())
        })
        .unwrap();
    let call = |method: &str, path: &str, body: Option<Value>| {
        let mut request = HttpRequest::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"));
        if body.is_some() {
            request = request.header("content-type", "application/json");
        }
        app.clone().oneshot(
            request
                .body(
                    body.map(|b| Body::from(b.to_string()))
                        .unwrap_or_else(Body::empty),
                )
                .unwrap(),
        )
    };
    let response = call(
        "POST",
        "/api/narration/plan",
        Some(json!({"chapterId":"John:3","version":"web"})),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let plan = data(response).await;
    let url = plan["units"][0]["url"].as_str().unwrap();
    assert_eq!(
        call("GET", url, None).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    f.auth
        .store
        .with_connection(|db| {
            db.execute("DELETE FROM native_session", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        call("GET", url, None).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    task.abort();
}

#[tokio::test]
async fn allowance_is_persistent_failures_count_and_disk_limit_does_not_block_hits() {
    let f = Fixture::new();
    let (provider, calls, fail, task) = mock().await;
    let unit_chars = catalog::resolve(&f.root, &f.library, "John:3", "web")
        .unwrap()
        .units[0]
        .chars()
        .count() as u64;
    let cache = f.cache_with_characters(unit_chars);
    let app = f.app(cache.clone(), provider.clone());
    let url = plan_url(&app, &f.cookie).await;
    fail.store(true, Ordering::SeqCst);
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::BAD_GATEWAY
    );
    drop(app);
    drop(cache);
    let cache = f.cache_with_characters(unit_chars);
    let app = f.app(cache.clone(), provider.clone());
    fail.store(false, Ordering::SeqCst);
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // Explicit fixture character-budget increase allows one retry. Completed clip remains readable
    // when the storage ceiling is subsequently reduced below existing disk usage.
    drop(app);
    drop(cache);
    let cache = f.cache_with_characters(2 * unit_chars);
    let app = f.app(cache.clone(), provider.clone());
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    let filler = std::fs::File::create(f.root.join("cache/full-fixture")).unwrap();
    filler.set_len(64 * 1024 * 1024).unwrap();
    assert_eq!(
        plan_url(&app, &f.cookie).await,
        url,
        "full cache must allow replay via the actual Play plan path"
    );
    let missing_id = "c".repeat(64);
    assert!(cache
        .describe(&[(
            missing_id.clone(),
            Descriptor {
                account: "private-owner".into(),
                chapter: "John:4".into(),
                version: "web".into(),
                unit: 0
            }
        )])
        .is_err());
    assert!(
        cache.descriptor(&missing_id).is_err(),
        "rejected plan must not grow persistent descriptors"
    );

    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    task.abort();
}

#[test]
fn exact_identity_covers_account_version_source_voice_speed_and_protocol_and_cache_is_exclusive() {
    let s = SpeechSettings::default();
    let key = |owner: &str, version: &str, edition: &str, text: &str, settings: &SpeechSettings| {
        clip_id(owner, "John:3", version, 0, edition, text, settings)
    };
    let base = key("owner", "web", "edition1", "canonical text", &s);
    for changed in [
        key("other", "web", "edition1", "canonical text", &s),
        key("owner", "msb", "edition1", "canonical text", &s),
        key("owner", "web", "edition2", "canonical text", &s),
        key("owner", "web", "edition1", "changed text", &s),
        key(
            "owner",
            "web",
            "edition1",
            "canonical text",
            &SpeechSettings {
                voice: "marin".into(),
                ..s.clone()
            },
        ),
        key(
            "owner",
            "web",
            "edition1",
            "canonical text",
            &SpeechSettings {
                speed: 0.9,
                ..s.clone()
            },
        ),
    ] {
        assert_ne!(base, changed);
    }
    assert!(cache::valid_id(&base));
    assert!(!cache::valid_id("../../secrets"));
    assert!(!cache::valid_id(&"A".repeat(64)));
    let f = Fixture::new();
    let cache = f.cache();
    assert!(
        Cache::open(
            f.root.join("cache"),
            Limits {
                daily_characters: 1000,
                max_disk_bytes: 64 * 1024 * 1024,
                concurrency: 1
            }
        )
        .is_err(),
        "second writer must not bypass dedup or allowance"
    );
    drop(cache);
    std::fs::write(f.root.join("cache/interrupted.partial"), b"not audio").unwrap();
    let _cache = f.cache();
    assert!(!f.root.join("cache/interrupted.partial").exists());
}

#[tokio::test]
async fn pending_synthesis_reserves_space_against_concurrent_plan_metadata() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider);
    let url = plan_url(&app, &f.cookie).await;
    let used = std::fs::read_dir(f.root.join("cache"))
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum::<u64>();
    let ceiling = 64 * 1024 * 1024;
    let filler = std::fs::File::create(f.root.join("cache/quota-fixture")).unwrap();
    filler
        .set_len(ceiling - used - cache::MAX_CLIP_BYTES - 32 * 1024 - 4096)
        .unwrap();
    let app2 = app.clone();
    let cookie = f.cookie.clone();
    let playing =
        tokio::spawn(async move { request(&app2, "GET", &url, Some(&cookie), None).await });
    for _ in 0..100 {
        if calls.load(Ordering::SeqCst) == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let new = "d".repeat(64);
    let rejected = cache.describe(&[(
        new.clone(),
        Descriptor {
            account: "owner".into(),
            chapter: "John:4".into(),
            version: "web".into(),
            unit: 0,
        },
    )]);
    assert_eq!(
        rejected.unwrap_err().status,
        StatusCode::INSUFFICIENT_STORAGE,
        "new plans must not consume the pending clip's reserved space"
    );
    assert!(cache.descriptor(&new).is_err());
    assert_eq!(playing.await.unwrap().status(), StatusCode::OK);
    let actual = std::fs::read_dir(f.root.join("cache"))
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum::<u64>();
    assert!(actual <= ceiling);
    task.abort();
}

#[tokio::test]
async fn even_two_allowlisted_accounts_cannot_read_each_others_clips() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let other = f.token_for("second-owner@example.test", "second-owner-subject");
    let cache_for_job = f.cache();
    let app = routes(Arc::new(Routes {
        accounts: f.accounts.clone(),
        root: f.root.clone(),
        library: f.library.clone(),
        service: Some(Arc::new(Service {
            storage: None,
            published: None,
            owners: HashSet::from([
                "owner@example.test".into(),
                "second-owner@example.test".into(),
            ]),
            jobs: jobs::Jobs::open(cache_for_job.clone()).unwrap(),
            cache: cache_for_job,
            settings: SpeechSettings::default(),
            provider: Arc::new(provider),
            resolution_slots: Arc::new(tokio::sync::Semaphore::new(2)),
        })),
    }));
    let first = plan_url(&app, &f.cookie).await;
    let second = plan_url(&app, &other).await;
    assert_ne!(first, second);
    assert_eq!(
        request(&app, "GET", &first, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        request(&app, "GET", &first, Some(&other), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(&app, "GET", &second, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        request(&app, "GET", &second, Some(&other), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    task.abort();
}

#[tokio::test]
async fn audio_done_then_incomplete_or_cancelled_never_promotes_and_completed_retry_replays_after_restart(
) {
    let f = Fixture::new();
    let (provider, calls, _, task) =
        mock_with_statuses(vec!["incomplete", "cancelled", "completed"]).await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider.clone());
    let url = plan_url(&app, &f.cookie).await;
    for status in ["incomplete", "cancelled"] {
        // Mock sends real partial PCM, transcript and output_audio.done before
        // the non-completed final response.done. Neither done marker suffices.
        assert_eq!(
            request(&app, "GET", &url, Some(&f.cookie), None)
                .await
                .status(),
            StatusCode::BAD_GATEWAY,
            "{status}"
        );
        assert!(
            std::fs::read_dir(f.root.join("cache")).unwrap().all(|e| !e
                .unwrap()
                .path()
                .extension()
                .is_some_and(|ext| ext == "wav" || ext == "partial")),
            "{status} must not promote partial audio"
        );
    }
    let complete = request(&app, "GET", &url, Some(&f.cookie), None).await;
    assert_eq!(complete.status(), StatusCode::OK);
    let expected = complete.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&expected[..4], b"RIFF");
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    drop(app);
    drop(cache);
    task.abort();
    let restarted = f.app(f.cache(), provider);
    assert_eq!(plan_url(&restarted, &f.cookie).await, url);
    let replay = request(&restarted, "GET", &url, Some(&f.cookie), None).await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(
        replay.into_body().collect().await.unwrap().to_bytes(),
        expected
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "retained completed retry must replay with provider stopped"
    );
}

#[tokio::test]
async fn on_prayer_submits_modernization_even_for_original_alias_and_only_changed_text_misses() {
    let f = Fixture::with_on_prayer();
    let submitted = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (provider, calls, _, task) = mock_with_capture(Vec::new(), Some(submitted.clone())).await;
    let app = f.app(f.cache(), provider);
    let get_plan = |version: &'static str| {
        request(
            &app,
            "POST",
            "/api/narration/plan",
            Some(&f.cookie),
            Some(json!({"chapterId":"anf03:vi.iv.i","version":version})),
        )
    };
    let original_alias = data(get_plan("original").await).await;
    let modernized = data(get_plan("modernized").await).await;
    assert_eq!(
        original_alias, modernized,
        "visual text mode must not create a different narration identity"
    );
    assert_eq!(modernized["version"], "modernized");
    let units = modernized["units"].as_array().unwrap();
    for unit in units {
        assert_eq!(
            request(
                &app,
                "GET",
                unit["url"].as_str().unwrap(),
                Some(&f.cookie),
                None
            )
            .await
            .status(),
            StatusCode::OK
        );
    }
    let spoken = submitted.lock().unwrap().concat();
    assert!(spoken.contains("a new piece of cloth be sewn to a new garment"));
    assert!(!spoken.contains("a new breadth be sewn to a new garment"));
    let count = calls.load(Ordering::SeqCst);
    let replay = data(get_plan("original").await).await;
    let saved = replay["savedPrefix"].as_array().unwrap();
    assert_eq!(saved.len(), units.len());
    for (cached, unit) in saved.iter().zip(units) {
        assert_eq!(cached["id"], unit["id"]);
        assert_eq!(
            cached["url"],
            format!("/api/narration/saved/{}", unit["id"].as_str().unwrap())
        );
    }
    let mut expected_replay = modernized.clone();
    expected_replay["savedPrefix"] = replay["savedPrefix"].clone();
    assert_eq!(replay, expected_replay,"only free saved-audio availability changes after generation; canonical identity stays identical");
    assert_eq!(
        request(
            &app,
            "GET",
            units[0]["url"].as_str().unwrap(),
            Some(&f.cookie),
            None
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        count,
        "visual toggle must not synthesize another copy"
    );
    let path = f
        .root
        .join("public/church-fathers-preview/chapters/anf03_vi.iv.i.json");
    let mut changed: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    changed["verses"][0]["modernizedText"] =
        json!("A changed canonical modernization begins here.");
    std::fs::write(path, serde_json::to_vec(&changed).unwrap()).unwrap();
    let revised = data(get_plan("modernized").await).await;
    assert_ne!(revised["units"][0]["id"], units[0]["id"]);
    assert_eq!(
        request(
            &app,
            "GET",
            revised["units"][0]["url"].as_str().unwrap(),
            Some(&f.cookie),
            None
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        count + 1,
        "changed resolved modernization must miss"
    );
    assert!(submitted
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .starts_with("A changed canonical modernization begins here."));
    task.abort();
}

#[tokio::test]
async fn actual_canary_typography_promotes_only_complete_matching_audio_and_replays_after_reopen() {
    let f = Fixture::new();
    let canary: Value =
        serde_json::from_str(include_str!("fixtures/on-prayer-canary.json")).unwrap();
    let source = canary["source"].as_str().unwrap().to_owned();
    let transcript = canary["transcript"].as_str().unwrap().to_owned();
    let wrong_words = transcript.replace("new piece of cloth", "new breadth");
    assert_ne!(wrong_words, transcript);
    let (provider, calls, _, task) = mock_with_transcripts(
        vec![
            "incomplete",
            "cancelled",
            "failed",
            "completed",
            "completed",
        ],
        None,
        vec![
            transcript.clone(),
            transcript.clone(),
            transcript.clone(),
            wrong_words,
            transcript,
        ],
    )
    .await;
    let provider = Arc::new(provider);
    let settings = provider::SpeechSettings::default();
    let id = cache::clip_id(
        "owner-test",
        "anf03:vi.iv.i",
        "modernized",
        0,
        "canary-fixture",
        &source,
        &settings,
    );
    let cache = f.cache();
    for (attempt, invalid) in ["incomplete", "cancelled", "failed", "wrong words"]
        .iter()
        .enumerate()
    {
        assert!(
            cache
                .clip(
                    id.clone(),
                    source.clone(),
                    settings.clone(),
                    provider.clone()
                )
                .await
                .is_err(),
            "{invalid}"
        );
        assert_eq!(calls.load(Ordering::SeqCst), attempt + 1);
        assert!(
            std::fs::read_dir(f.root.join("cache")).unwrap().all(|e| !e
                .unwrap()
                .path()
                .extension()
                .is_some_and(|ext| ext == "wav" || ext == "partial")),
            "{invalid} must not promote audio"
        );
    }
    let accepted = cache
        .clip(
            id.clone(),
            source.clone(),
            settings.clone(),
            provider.clone(),
        )
        .await
        .unwrap();
    assert_eq!(&accepted[..4], b"RIFF");
    assert!(accepted[44..].iter().any(|b| *b != 0));
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    drop(cache);
    task.abort();
    task.await.unwrap_err();
    // With the mock server stopped and a one-character budget, a miss cannot
    // succeed or contact the provider. Only the atomically promoted WAV replays.
    let reopened = cache::Cache::open(
        f.root.join("cache"),
        cache::Limits {
            daily_characters: 1,
            max_disk_bytes: 64 * 1024 * 1024,
            concurrency: 1,
        },
    )
    .unwrap();
    let replay = reopened.clip(id, source, settings, provider).await.unwrap();
    assert_eq!(replay, accepted);
    assert_eq!(calls.load(Ordering::SeqCst), 5);
}

#[tokio::test]
async fn cedar_default_cannot_reuse_marin_clip_and_both_replay_without_provider() {
    let f = Fixture::new();
    let settings = SpeechSettings::default();
    assert_eq!(settings.voice, "cedar");
    assert!(settings.valid());
    let marin = SpeechSettings {
        voice: "marin".into(),
        ..settings.clone()
    };
    let source = "A new piece of cloth is sewn to a new garment.".to_owned();
    let identity = |speech: &SpeechSettings| {
        clip_id(
            "voice-test-owner",
            "anf03:vi.iv.i",
            "modernized",
            0,
            "voice-test-edition",
            &source,
            speech,
        )
    };
    let old_id = identity(&marin);
    let new_id = identity(&settings);
    assert_ne!(old_id, new_id, "Cedar must not replay the prior voice");
    let (provider, calls, _, task) = mock().await;
    let provider = Arc::new(provider);
    let cache = f.cache();
    let old = cache
        .clip(
            old_id.clone(),
            source.clone(),
            marin.clone(),
            provider.clone(),
        )
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let new = cache
        .clip(
            new_id.clone(),
            source.clone(),
            settings.clone(),
            provider.clone(),
        )
        .await
        .unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "Cedar is a distinct cache miss even with Marin retained"
    );
    drop(cache);
    task.abort();
    task.await.unwrap_err();
    let reopened = Cache::open(
        f.root.join("cache"),
        Limits {
            daily_characters: 0,
            max_disk_bytes: 64 * 1024 * 1024,
            concurrency: 1,
        },
    )
    .unwrap();
    for (id, voice, expected) in [(old_id, marin, old), (new_id, settings, new)] {
        assert_eq!(
            reopened
                .clip(id, source.clone(), voice, provider.clone())
                .await
                .unwrap(),
            expected
        );
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "Post-reopen replay must use neither provider nor budget"
    );
}

async fn chapter_plan(app: &Router, cookie: &str, chapter: &str) -> Value {
    let response = request(
        app,
        "POST",
        "/api/narration/plan",
        Some(cookie),
        Some(
            json!({"chapterId":chapter,"version":if chapter=="John:3" {"web"} else {"modernized"}}),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    data(response).await
}
async fn wait_chapter(app: &Router, cookie: &str, plan: &Value) -> Value {
    for _ in 0..300 {
        let status = data(
            request(
                app,
                "GET",
                plan["job"]["statusUrl"].as_str().unwrap(),
                Some(cookie),
                None,
            )
            .await,
        )
        .await;
        if status["state"] != "running" {
            return status;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("chapter did not reach terminal state")
}
fn start_path(plan: &Value) -> &str {
    plan["job"]["startUrl"].as_str().unwrap()
}
const INTENT_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const INTENT_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

#[tokio::test]
async fn chapter_batches_finish_without_fetching_units_and_reopen_as_one_ranged_file() {
    let f = Fixture::with_on_prayer();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache_with_characters(0);
    rusqlite::Connection::open(f.root.join("cache/cache.sqlite"))
        .unwrap()
        .execute(
            "INSERT INTO allowance VALUES (unixepoch()/86400,13,5000)",
            [],
        )
        .unwrap();
    let app = f.app(cache.clone(), provider);
    let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    let count = plan["units"].as_array().unwrap().len();
    assert!(count > 1);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let (a, b) = tokio::join!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        ),
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_B}))
        )
    );
    assert_eq!(a.status(), StatusCode::OK);
    assert_eq!(b.status(), StatusCode::OK);
    let done = wait_chapter(&app, &f.cookie, &plan).await;
    assert_eq!(done["state"], "complete");
    assert_eq!(done["completedUnits"], count);
    assert_eq!(calls.load(Ordering::SeqCst), count);
    let source_characters = catalog::resolve(&f.root, &f.library, "anf03:vi.iv.i", "modernized")
        .unwrap()
        .units
        .iter()
        .map(|unit| unit.chars().count() as u64)
        .sum::<u64>();
    assert_eq!(
        f.reserved_usage(),
        (13 + count as u64, 5000 + source_characters)
    );
    let url = done["completedChapter"]["url"].as_str().unwrap().to_owned();
    let bytes = request(&app, "GET", &url, Some(&f.cookie), None)
        .await
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(
        u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize,
        bytes.len() - 44
    );
    let expected_pcm = plan["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            std::fs::read(cache.unit_path(u["id"].as_str().unwrap()).unwrap()).unwrap()[44..]
                .to_vec()
        })
        .flatten()
        .collect::<Vec<_>>();
    assert_eq!(&bytes[44..], expected_pcm);
    assert_eq!(
        request(&app, "GET", &url, None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let other = f.token_for("other@example.test", "other");
    assert_eq!(
        request(&app, "GET", &url, Some(&other), None)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let ranged = app
        .clone()
        .oneshot(
            HttpRequest::builder()
                .uri(&url)
                .header("cookie", &f.cookie)
                .header("range", "bytes=44-51")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        ranged.into_body().collect().await.unwrap().to_bytes(),
        &bytes[44..52]
    );
    let head = request(&app, "HEAD", &url, Some(&f.cookie), None).await;
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(
        head.headers()["content-length"]
            .to_str()
            .unwrap()
            .parse::<usize>()
            .unwrap(),
        bytes.len()
    );
    assert!(head
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .is_empty());
    drop(app);
    drop(cache);
    task.abort();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let cache = f.cache_with_characters(0);
    let offline = ProviderConfig::loopback("ws://127.0.0.1:1".into());
    let app = f.app(cache, offline);
    let replay = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    assert_eq!(replay["completedChapter"]["url"], url);
    assert_eq!(
        request(&app, "GET", &url, Some(&f.cookie), None)
            .await
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes(),
        bytes
    );
    assert_eq!(calls.load(Ordering::SeqCst), count);
}

#[tokio::test]
async fn chapter_allowance_stops_resumably_and_unit_get_never_retries_failed_job() {
    let f = Fixture::with_on_prayer();
    let (provider, calls, _, task) = mock().await;
    let first_unit_chars = catalog::resolve(&f.root, &f.library, "anf03:vi.iv.i", "modernized")
        .unwrap()
        .units[0]
        .chars()
        .count() as u64;
    let cache = f.cache_with_characters(first_unit_chars);
    let app = f.app(cache.clone(), provider.clone());
    let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let stopped = wait_chapter(&app, &f.cookie, &plan).await;
    assert_eq!(stopped["state"], "budget");
    assert_eq!(stopped["completedUnits"], 1);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(stopped["completedChapter"].is_null());
    assert_eq!(
        request(
            &app,
            "GET",
            plan["units"][0]["url"].as_str().unwrap(),
            Some(&f.cookie),
            None
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "GET",
            plan["units"][1]["url"].as_str().unwrap(),
            Some(&f.cookie),
            None
        )
        .await
        .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_B}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        wait_chapter(&app, &f.cookie, &plan).await["state"],
        "budget"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    task.abort();
}

#[tokio::test]
async fn cancel_before_start_is_durable_and_fresh_intent_can_resume() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider.clone());
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    let cancel = plan["job"]["cancelUrl"].as_str().unwrap();
    assert_eq!(
        request(
            &app,
            "POST",
            cancel,
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    drop(app);
    drop(cache);
    let app = f.app(f.cache(), provider);
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_B}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        wait_chapter(&app, &f.cookie, &plan).await["state"],
        "complete"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    task.abort();
}

#[test]
fn chapter_range_parser_rejects_invalid_or_multiple_ranges() {
    assert_eq!(audio_range(None, 100), Some((0, 99, false)));
    assert_eq!(audio_range(Some("bytes=90-200"), 100), Some((90, 99, true)));
    assert_eq!(audio_range(Some("bytes=-10"), 100), Some((90, 99, true)));
    for invalid in [
        "bytes=100-",
        "bytes=9-2",
        "bytes=0-1,4-5",
        "bytes=-0",
        "other=0-2",
    ] {
        assert_eq!(audio_range(Some(invalid), 100), None);
    }
}

fn regression_routes(f: &Fixture, cache: Arc<Cache>, provider: ProviderConfig) -> Arc<Routes> {
    Arc::new(Routes {
        accounts: f.accounts.clone(),
        root: f.root.clone(),
        library: f.library.clone(),
        service: Some(Arc::new(Service {
            storage: None,
            published: None,
            owners: HashSet::from(["owner@example.test".into()]),
            jobs: jobs::Jobs::open(cache.clone()).unwrap(),
            cache,
            settings: SpeechSettings::default(),
            provider: Arc::new(provider),
            resolution_slots: Arc::new(tokio::sync::Semaphore::new(2)),
        })),
    })
}

#[tokio::test]
async fn chapter_recovery_reuses_published_file_and_stale_start_cannot_reset_completion() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let state = regression_routes(&f, cache.clone(), provider);
    let app = routes(state.clone());
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    let id = plan["job"]["id"].as_str().unwrap();
    let stale = state
        .service
        .as_ref()
        .unwrap()
        .jobs
        .get(id)
        .unwrap()
        .unwrap();
    assert_eq!(stale.state, "ready");
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let completed = wait_chapter(&app, &f.cookie, &plan).await;
    assert_eq!(completed["state"], "complete");
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let url = completed["completedChapter"]["url"].as_str().unwrap();
    let expected = request(&app, "GET", url, Some(&f.cookie), None)
        .await
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let mut headers = HeaderMap::new();
    headers.insert("cookie", f.cookie.parse().unwrap());
    let (user, _) = owner(&state, &headers, false).await.unwrap();
    state
        .service
        .as_ref()
        .unwrap()
        .jobs
        .start(stale, INTENT_B.into(), state.clone(), user, headers)
        .unwrap();
    assert_eq!(state.service.as_ref().unwrap().jobs.get(id).unwrap().unwrap().state, "complete", "start must reload the current record rather than overwrite completion with a stale ready record");
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Simulate a crash after atomic file publication but before the terminal DB
    // update. Unit and chapter files are real outputs of the mock protocol path.
    let mut interrupted = state
        .service
        .as_ref()
        .unwrap()
        .jobs
        .get(id)
        .unwrap()
        .unwrap();
    interrupted.state = "running".into();
    interrupted.completed = 0;
    cache
        .job_put(id, &serde_json::to_string(&interrupted).unwrap())
        .unwrap();
    drop(app);
    drop(state);
    drop(cache);
    task.abort();
    task.await.unwrap_err();
    let cache = Cache::open(
        f.root.join("cache"),
        Limits {
            daily_characters: 0,
            max_disk_bytes: 64 * 1024 * 1024,
            concurrency: 1,
        },
    )
    .unwrap();
    let state = regression_routes(
        &f,
        cache,
        ProviderConfig::loopback("ws://127.0.0.1:1".into()),
    );
    assert_eq!(
        state
            .service
            .as_ref()
            .unwrap()
            .jobs
            .get(id)
            .unwrap()
            .unwrap()
            .state,
        "interrupted"
    );
    let app = routes(state);
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_B}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        wait_chapter(&app, &f.cookie, &plan).await["state"],
        "complete"
    );
    assert_eq!(
        request(&app, "GET", url, Some(&f.cookie), None)
            .await
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes(),
        expected
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "recovery needs neither provider access nor a generation budget"
    );
}

#[tokio::test]
async fn chapter_parallel_plans_preserve_live_job_and_do_not_start_more_generation() {
    let f = Fixture::new();
    let submitted = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (provider, calls, _, task) = mock_with_capture(Vec::new(), Some(submitted.clone())).await;
    let cache = f.cache();
    let state = regression_routes(&f, cache, provider);
    let app = routes(state.clone());
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    for _ in 0..200 {
        if !submitted.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    assert_eq!(submitted.lock().unwrap().len(), 1);
    let selected = catalog::resolve(&f.root, &f.library, "John:3", "web").unwrap();
    let account = state
        .service
        .as_ref()
        .unwrap()
        .jobs
        .get(plan["job"]["id"].as_str().unwrap())
        .unwrap()
        .unwrap()
        .account;
    let units = plan["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let barrier = Arc::new(std::sync::Barrier::new(16));
    let threads = (0..16)
        .map(|_| {
            let jobs = state.service.as_ref().unwrap().jobs.clone();
            let selected = selected.clone();
            let account = account.clone();
            let units = units.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                let described = jobs.describe(&account, &selected, units).unwrap();
                assert!(described.activated);
                assert_ne!(
                    described.state, "ready",
                    "parallel planning must never overwrite an activated job"
                );
                described.id
            })
        })
        .collect::<Vec<_>>();
    for thread in threads {
        assert_eq!(thread.join().unwrap(), plan["job"]["id"].as_str().unwrap());
    }
    assert_eq!(
        wait_chapter(&app, &f.cookie, &plan).await["state"],
        "complete"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    task.abort();
}

#[tokio::test]
async fn chapter_stop_or_revocation_finishes_only_inflight_unit_and_explicit_play_resumes() {
    for revoke_session in [false, true] {
        let f = Fixture::with_on_prayer();
        let submitted = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (provider, calls, _, task) =
            mock_with_capture(Vec::new(), Some(submitted.clone())).await;
        let cache = f.cache();
        let app = f.app(cache.clone(), provider);
        let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
        let units = plan["units"].as_array().unwrap();
        assert!(units.len() > 1);
        assert_eq!(
            request(
                &app,
                "POST",
                start_path(&plan),
                Some(&f.cookie),
                Some(json!({"intent":INTENT_A}))
            )
            .await
            .status(),
            StatusCode::OK
        );
        for _ in 0..200 {
            if !submitted.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        assert_eq!(submitted.lock().unwrap().len(), 1);
        if revoke_session {
            f.auth
                .sign_out(f.cookie.split_once('=').unwrap().1)
                .unwrap();
        } else {
            assert_eq!(
                request(
                    &app,
                    "POST",
                    plan["job"]["cancelUrl"].as_str().unwrap(),
                    Some(&f.cookie),
                    Some(json!({"intent":INTENT_A}))
                )
                .await
                .status(),
                StatusCode::OK
            );
        }
        let mut terminal = None;
        for _ in 0..300 {
            let record: jobs::Record = serde_json::from_str(
                &cache
                    .job_get(plan["job"]["id"].as_str().unwrap())
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            if record.state != "running" {
                terminal = Some(record);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let stopped = terminal.expect("cancel or revoked session must stop the chapter job");
        assert_eq!(
            stopped.state,
            if revoke_session {
                "failed"
            } else {
                "cancelled"
            }
        );
        assert_eq!(stopped.completed, 1);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "no second unit may be charged after Stop or session revocation"
        );
        let first =
            std::fs::read(cache.unit_path(units[0]["id"].as_str().unwrap()).unwrap()).unwrap();
        assert!(!cache
            .unit_path(units[1]["id"].as_str().unwrap())
            .unwrap()
            .exists());
        if revoke_session {
            assert_eq!(
                request(
                    &app,
                    "GET",
                    units[0]["url"].as_str().unwrap(),
                    Some(&f.cookie),
                    None
                )
                .await
                .status(),
                StatusCode::UNAUTHORIZED
            );
        } else {
            assert_eq!(
                request(
                    &app,
                    "GET",
                    units[1]["url"].as_str().unwrap(),
                    Some(&f.cookie),
                    None
                )
                .await
                .status(),
                StatusCode::BAD_GATEWAY
            );
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "a failed-unit HTTP fetch must not restart generation"
        );
        let cookie = if revoke_session {
            f.token_for("owner@example.test", "owner-subject")
        } else {
            f.cookie.clone()
        };
        assert_eq!(
            request(
                &app,
                "POST",
                start_path(&plan),
                Some(&cookie),
                Some(json!({"intent":INTENT_B}))
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            wait_chapter(&app, &cookie, &plan).await["state"],
            "complete"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            units.len(),
            "explicit resume reuses the first completed unit"
        );
        assert_eq!(
            std::fs::read(cache.unit_path(units[0]["id"].as_str().unwrap()).unwrap()).unwrap(),
            first
        );
        task.abort();
    }
}

#[tokio::test]
async fn interrupted_chapter_reopens_at_full_storage_and_saved_units_remain_free() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider);
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    let unit = plan["units"][0]["url"].as_str().unwrap();
    assert_eq!(
        request(&app, "GET", unit, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    let id = plan["job"]["id"].as_str().unwrap();
    let mut record: jobs::Record =
        serde_json::from_str(&cache.job_get(id).unwrap().unwrap()).unwrap();
    record.state = "running".into();
    record.activated = true;
    cache
        .job_put(id, &serde_json::to_string(&record).unwrap())
        .unwrap();
    drop(app);
    drop(cache);
    task.abort();
    // Fill to the configured ceiling; startup must not need another metadata
    // write just to classify the prior process's interrupted job.
    let filler = f.root.join("cache/full-storage-fixture");
    std::fs::File::create(&filler)
        .unwrap()
        .set_len(2 * cache::MAX_CLIP_BYTES)
        .unwrap();
    let ceiling = std::fs::read_dir(f.root.join("cache"))
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum::<u64>();
    let cache = Cache::open(
        f.root.join("cache"),
        Limits {
            daily_characters: 0,
            max_disk_bytes: ceiling,
            concurrency: 1,
        },
    )
    .unwrap();
    let app = f.app(cache, ProviderConfig::loopback("ws://127.0.0.1:1".into()));
    let status = data(
        request(
            &app,
            "GET",
            plan["job"]["statusUrl"].as_str().unwrap(),
            Some(&f.cookie),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(status["state"], "interrupted");
    assert_eq!(
        request(&app, "GET", unit, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn chapter_progress_counts_saved_units_after_a_gap_without_charging_status_reads() {
    let f = Fixture::with_on_prayer();
    let (provider, calls, _, task) = mock().await;
    let chapter = catalog::resolve(&f.root, &f.library, "anf03:vi.iv.i", "modernized").unwrap();
    let count = chapter.units.len();
    assert!(count > 1);
    let paid_characters = chapter
        .units
        .iter()
        .skip(1)
        .map(|unit| unit.chars().count() as u64)
        .sum();
    let app = f.app(f.cache_with_characters(paid_characters), provider);
    let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    for unit in plan["units"].as_array().unwrap().iter().skip(1) {
        assert_eq!(
            request(
                &app,
                "GET",
                unit["url"].as_str().unwrap(),
                Some(&f.cookie),
                None
            )
            .await
            .status(),
            StatusCode::OK
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), count - 1);
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let status = wait_chapter(&app, &f.cookie, &plan).await;
    assert_eq!(status["state"], "budget");
    assert_eq!(status["completedUnits"], count - 1);
    assert_eq!(status["totalUnits"], count);
    for _ in 0..3 {
        assert_eq!(
            data(
                request(
                    &app,
                    "GET",
                    plan["job"]["statusUrl"].as_str().unwrap(),
                    Some(&f.cookie),
                    None
                )
                .await
            )
            .await["completedUnits"],
            count - 1
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), count - 1);
    task.abort();
}

#[tokio::test]
async fn failed_job_retains_a_safe_provider_reason_across_restart() {
    let f = Fixture::new();
    let (provider, calls, fail, task) = mock().await;
    fail.store(true, Ordering::SeqCst);
    let cache = f.cache();
    let app = f.app(cache.clone(), provider);
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    assert_eq!(
        request(
            &app,
            "POST",
            start_path(&plan),
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let status = wait_chapter(&app, &f.cookie, &plan).await;
    assert_eq!(status["state"], "failed");
    assert_eq!(status["failureCode"], "provider_unavailable");
    assert!(!status.to_string().contains("private provider detail"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    drop(app);
    drop(cache);
    task.abort();
    let app = f.app(
        f.cache_with_characters(0),
        ProviderConfig::loopback("ws://127.0.0.1:1".into()),
    );
    let reopened = data(
        request(
            &app,
            "GET",
            plan["job"]["statusUrl"].as_str().unwrap(),
            Some(&f.cookie),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(reopened["failureCode"], "provider_unavailable");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn existing_saved_plan_reports_only_the_valid_contiguous_prefix_without_generation() {
    let f = Fixture::with_on_prayer();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider);
    let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    let units = plan["units"].as_array().unwrap();
    assert!(units.len() > 2);
    assert_eq!(plan["savedPrefix"], json!([]));
    for index in [0, 2] {
        assert_eq!(
            request(
                &app,
                "GET",
                units[index]["url"].as_str().unwrap(),
                Some(&f.cookie),
                None
            )
            .await
            .status(),
            StatusCode::OK
        );
    }
    let before = f.reserved_usage();
    let replanned = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    let prefix = replanned["savedPrefix"].as_array().unwrap();
    assert_eq!(
        prefix.len(),
        1,
        "a cached later unit must not bridge a missing unit"
    );
    assert_eq!(prefix[0]["id"], units[0]["id"]);
    assert_eq!(
        prefix[0]["url"],
        format!("/api/narration/saved/{}", units[0]["id"].as_str().unwrap())
    );
    let path = cache.unit_path(units[0]["id"].as_str().unwrap()).unwrap();
    let original = std::fs::read(&path).unwrap();
    assert_eq!(prefix[0]["bytes"], original.len());
    assert!(prefix[0]["durationSeconds"].as_f64().unwrap() > 0.0);
    assert_eq!(replanned["job"]["id"], plan["job"]["id"]);
    assert!(replanned["completedChapter"].is_null());
    // A same-sized corrupt header must not be advertised as saved audio.
    let mut corrupt = original.clone();
    corrupt[24..28].copy_from_slice(&44_100u32.to_le_bytes());
    std::fs::write(&path, corrupt).unwrap();
    assert_eq!(
        chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await["savedPrefix"],
        json!([])
    );
    let invalid_saved = format!("/api/narration/saved/{}", units[0]["id"].as_str().unwrap());
    let invalid = request(&app, "GET", &invalid_saved, Some(&f.cookie), None).await;
    assert_eq!(invalid.status(), StatusCode::NOT_FOUND);
    assert_eq!(data(invalid).await["code"], "saved_audio_missing");
    assert_eq!(f.reserved_usage(), before);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    task.abort();
}

#[tokio::test]
async fn existing_saved_route_streams_ranges_head_and_restart_replay_without_charging() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider);
    let generated = plan_url(&app, &f.cookie).await;
    let response = request(&app, "GET", &generated, Some(&f.cookie), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let saved = generated.replace("/audio/", "/saved/");
    let before = f.reserved_usage();
    let hit = request(&app, "GET", &saved, Some(&f.cookie), None).await;
    assert_eq!(hit.status(), StatusCode::OK);
    assert_eq!(hit.headers()["cache-control"], "private, no-store");
    assert_eq!(hit.headers()["accept-ranges"], "bytes");
    assert_eq!(hit.into_body().collect().await.unwrap().to_bytes(), bytes);
    let ranged = app
        .clone()
        .oneshot(
            HttpRequest::builder()
                .uri(&saved)
                .header("cookie", &f.cookie)
                .header("range", "bytes=44-51")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ranged.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        ranged.headers()["content-range"],
        format!("bytes 44-51/{}", bytes.len())
    );
    assert_eq!(
        ranged.into_body().collect().await.unwrap().to_bytes(),
        &bytes[44..52]
    );
    let invalid = app
        .clone()
        .oneshot(
            HttpRequest::builder()
                .uri(&saved)
                .header("cookie", &f.cookie)
                .header("range", "bytes=999999-")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    let head = request(&app, "HEAD", &saved, Some(&f.cookie), None).await;
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()["content-length"], bytes.len().to_string());
    assert!(head
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .is_empty());
    assert_eq!(f.reserved_usage(), before);
    drop(app);
    drop(cache);
    task.abort();
    task.await.unwrap_err();
    let app = f.app(
        f.cache_with_characters(0),
        ProviderConfig::loopback("ws://127.0.0.1:1".into()),
    );
    let replay = request(&app, "GET", &saved, Some(&f.cookie), None).await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(
        replay.into_body().collect().await.unwrap().to_bytes(),
        bytes
    );
    assert_eq!(f.reserved_usage(), before);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn existing_saved_misses_never_start_jobs_generate_or_charge() {
    let f = Fixture::new();
    let (provider, calls, _, task) = mock().await;
    let app = f.app(f.cache(), provider);
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    let saved = format!(
        "/api/narration/saved/{}",
        plan["units"][0]["id"].as_str().unwrap()
    );
    for _ in 0..3 {
        let missing = request(&app, "GET", &saved, Some(&f.cookie), None).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(data(missing).await["code"], "saved_audio_missing");
        assert_eq!(
            request(&app, "HEAD", &saved, Some(&f.cookie), None)
                .await
                .status(),
            StatusCode::NOT_FOUND
        );
    }
    let status = data(
        request(
            &app,
            "GET",
            plan["job"]["statusUrl"].as_str().unwrap(),
            Some(&f.cookie),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(status["state"], "ready");
    assert_eq!(status["completedUnits"], 0);
    assert_eq!(f.reserved_usage(), (0, 0));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    task.abort();
}

#[tokio::test]
async fn existing_saved_reads_revalidate_owner_settings_edition_and_current_text() {
    let f = Fixture::with_on_prayer();
    let (provider, calls, _, task) = mock().await;
    let cache = f.cache();
    let app = f.app(cache.clone(), provider.clone());
    let plan = chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await;
    let id = plan["units"][0]["id"].as_str().unwrap();
    assert_eq!(
        request(
            &app,
            "GET",
            plan["units"][0]["url"].as_str().unwrap(),
            Some(&f.cookie),
            None
        )
        .await
        .status(),
        StatusCode::OK
    );
    let saved = format!("/api/narration/saved/{id}");
    assert_eq!(
        request(&app, "GET", &saved, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::OK
    );
    let before = f.reserved_usage();
    assert_eq!(
        request(&app, "GET", &saved, None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let other = f.token_for("other@example.test", "other-saved-owner");
    let mut state = regression_routes(&f, cache.clone(), provider.clone());
    Arc::get_mut(Arc::get_mut(&mut state).unwrap().service.as_mut().unwrap())
        .unwrap()
        .owners
        .insert("other@example.test".into());
    let two_owners = routes(state);
    assert_eq!(
        request(&two_owners, "GET", &saved, Some(&other), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let mut state = regression_routes(&f, cache.clone(), provider.clone());
    Arc::get_mut(Arc::get_mut(&mut state).unwrap().service.as_mut().unwrap())
        .unwrap()
        .settings
        .voice = "marin".into();
    let different_voice = routes(state);
    assert_eq!(
        request(&different_voice, "GET", &saved, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let original = cache.descriptor(id).unwrap();
    let mut wrong_version = original.clone();
    wrong_version.version = "msb".into();
    let db = rusqlite::Connection::open(f.root.join("cache/cache.sqlite")).unwrap();
    db.execute(
        "UPDATE descriptors SET descriptor=? WHERE id=?",
        rusqlite::params![serde_json::to_string(&wrong_version).unwrap(), id],
    )
    .unwrap();
    assert_eq!(
        request(&app, "GET", &saved, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    db.execute(
        "UPDATE descriptors SET descriptor=? WHERE id=?",
        rusqlite::params![serde_json::to_string(&original).unwrap(), id],
    )
    .unwrap();
    let path = f
        .root
        .join("public/church-fathers-preview/chapters/anf03_vi.iv.i.json");
    let mut chapter: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    chapter["verses"][0]["modernizedText"] =
        json!("A changed canonical modernization begins here.");
    std::fs::write(&path, serde_json::to_vec(&chapter).unwrap()).unwrap();
    assert_eq!(
        request(&app, "GET", &saved, Some(&f.cookie), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        chapter_plan(&app, &f.cookie, "anf03:vi.iv.i").await["savedPrefix"],
        json!([])
    );
    assert_eq!(f.reserved_usage(), before);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    task.abort();
}

#[path = "mp3_job_test.rs"]
mod mp3_job_test;
