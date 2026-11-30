//! Issue method-specific redirects for the published recording catalog.
use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Router,
};
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use std::{collections::HashMap, env, fs, path::Path as FsPath, sync::Arc, time::Duration};

struct Audio {
    objects: HashMap<String, String>,
    signer: Option<(Bucket, Credentials)>,
}

pub fn router<S: Clone + Send + Sync + 'static>(root: &FsPath) -> Router<S> {
    let manifest = fs::read(root.join("public/audio-objects.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let signer = signing_config();
    if manifest.is_none() || signer.is_none() {
        tracing::warn!("S3 audio catalog or signing configuration unavailable");
    }
    Router::new()
        .route("/audio/{*recording}", get(redirect))
        .with_state(Arc::new(Audio {
            objects: manifest.unwrap_or_default(),
            signer,
        }))
}

pub(crate) fn signing_config() -> Option<(Bucket, Credentials)> {
    let name = env::var("CROSS_CANON_AUDIO_BUCKET").unwrap_or_else(|_| "crosscanon".into());
    let region = env::var("AWS_REGION")
        .or_else(|_| env::var("AWS_DEFAULT_REGION"))
        .unwrap_or_else(|_| "us-east-1".into());
    if !region
        .bytes()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return None;
    }
    let bucket = Bucket::new(
        format!("https://s3.{region}.amazonaws.com").parse().ok()?,
        UrlStyle::Path,
        name,
        region,
    )
    .ok()?;
    Some((
        bucket,
        Credentials::from_env().or_else(profile_credentials)?,
    ))
}

fn profile_credentials() -> Option<Credentials> {
    let path = env::var_os("AWS_SHARED_CREDENTIALS_FILE")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            Some(std::path::PathBuf::from(env::var_os("HOME")?).join(".aws/credentials"))
        })?;
    let profile = env::var("AWS_PROFILE").unwrap_or_else(|_| "botbox-s3".into());
    let ini = ini::Ini::load_from_file(path).ok()?;
    let data = ini.section(Some(&profile))?;
    let key = data.get("aws_access_key_id")?;
    let secret = data.get("aws_secret_access_key")?;
    Some(match data.get("aws_session_token") {
        Some(token) => Credentials::new_with_token(key, secret, token),
        None => Credentials::new(key, secret),
    })
}

async fn redirect(
    State(audio): State<Arc<Audio>>,
    Path(recording): Path<String>,
    method: Method,
) -> Response {
    let Some(key) = audio.objects.get(&recording) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((bucket, credentials)) = &audio.signer else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    // A whole book can span hours. Range/seek requests may reuse the URL.
    let ttl = Duration::from_secs(24 * 60 * 60);
    let url = if method == Method::HEAD {
        bucket.head_object(Some(credentials), key).sign(ttl)
    } else {
        bucket.get_object(Some(credentials), key).sign(ttl)
    };
    let mut response = Redirect::temporary(url.as_str()).into_response();
    response
        .headers_mut()
        .insert("cache-control", "private, no-store".parse().unwrap());
    response
        .headers_mut()
        .insert("x-cross-canon-resource", "rust".parse().unwrap());
    response
}
