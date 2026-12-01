use super::*;

#[tokio::test]
async fn owner_job_publishes_public_mp3_units_and_chapter() {
    if std::process::Command::new("lame")
        .arg("--version")
        .output()
        .is_err()
    {
        assert!(std::env::var_os("CROSS_CANON_REQUIRE_MP3_ENCODER").is_none());
        return;
    }
    use axum::extract::Request;
    use rusty_s3::{Bucket, Credentials, UrlStyle};
    use std::collections::HashMap;
    let objects = Arc::new(std::sync::Mutex::new(HashMap::<String, Vec<u8>>::new()));
    let storage = objects.clone();
    let handler = move |req: Request| {
        let storage = storage.clone();
        async move {
            let key = req.uri().path().to_owned();
            assert!(req.uri().query().unwrap().contains("X-Amz-Signature="));
            if req.method() == axum::http::Method::PUT {
                assert_eq!(req.headers()["content-type"], "audio/mpeg");
                assert!(key.ends_with(".mp3"));
                let body = axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024)
                    .await
                    .unwrap();
                assert_eq!(&body[13..17], b"Info");
                assert!(storage.lock().unwrap().insert(key, body.to_vec()).is_none());
                return StatusCode::OK.into_response();
            }
            let store = storage.lock().unwrap();
            match store.get(&key) {
                Some(bytes) => {
                    ([("content-length", bytes.len().to_string())], bytes.clone()).into_response()
                }
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }
    };
    let sock = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = sock.local_addr().unwrap().port();
    let fake = tokio::spawn(async move {
        axum::serve(sock, Router::new().fallback(handler))
            .await
            .unwrap()
    });
    let bucket = Bucket::new(
        format!("http://127.0.0.1:{port}").parse().unwrap(),
        UrlStyle::Path,
        "crosscanon",
        "us-east-1",
    )
    .unwrap();
    let creds = Credentials::new("test", "test");
    let f = Fixture::new();
    let (provider, calls, _, speech) = mock().await;
    let mut state = regression_routes(
        &f,
        Cache::open_mp3(
            f.root.join("cache"),
            Limits {
                daily_characters: 20000,
                max_disk_bytes: 64 * 1024 * 1024,
                concurrency: 1,
            },
        )
        .unwrap(),
        provider,
    );
    let service =
        Arc::get_mut(Arc::get_mut(&mut state).unwrap().service.as_mut().unwrap()).unwrap();
    let published = published::fixture(f.root.join("published"), (bucket.clone(), creds.clone()));
    service.storage = Some(storage::fixture(bucket, creds));
    service.published = Some(published.clone());
    let app = routes(state).merge(published.router());
    let plan = chapter_plan(&app, &f.cookie, "John:3").await;
    let start = start_path(&plan);
    assert_eq!(
        request(&app, "POST", start, None, Some(json!({"intent":INTENT_A})))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(
            &app,
            "POST",
            start,
            Some(&f.cookie),
            Some(json!({"intent":INTENT_A}))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        wait_chapter(&app, &f.cookie, &plan).await["state"],
        "complete"
    );
    let catalog = request(&app, "GET", "/api/recordings", None, None).await;
    let entries: Value = serde_json::from_slice(
        &axum::body::to_bytes(catalog.into_body(), 20000)
            .await
            .unwrap(),
    )
    .unwrap();
    let n = entries[0]["units"].as_array().unwrap().len();
    assert!(n > 0);
    assert_eq!(objects.lock().unwrap().len(), n + 1);
    let before = calls.load(Ordering::SeqCst);
    for id in entries[0]["units"]
        .as_array()
        .unwrap()
        .iter()
        .chain(std::iter::once(&entries[0]["complete"]))
    {
        let url = format!("/api/recordings/{}", id.as_str().unwrap());
        let res = request(&app, "GET", &url, None, None).await;
        assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
        let target = res.headers()["location"].to_str().unwrap();
        assert!(target.contains("/crosscanon/audio/john/"));
        assert_eq!(
            &reqwest::get(target).await.unwrap().bytes().await.unwrap()[13..17],
            b"Info"
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), before);
    fake.abort();
    speech.abort();
}
