//! Publish verified, immutable job output once. Every listener obtains a fresh
//! signed URL through an authenticated chapter or unit endpoint.
use super::Failure;
use axum::{
    http::Method,
    response::{IntoResponse, Redirect, Response},
};
use rusty_s3::{Bucket, Credentials, S3Action};
use std::{path::Path, time::Duration};

pub(super) struct Storage {
    bucket: Bucket,
    credentials: Credentials,
    client: reqwest::Client,
}

impl Storage {
    pub fn configured() -> anyhow::Result<Self> {
        let (bucket, credentials) = crate::audio::signing_config()
            .ok_or_else(|| anyhow::anyhow!("Missing S3 credentials for private audio"))?;
        Ok(Self {
            bucket,
            credentials,
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(600))
                .build()?,
        })
    }

    pub async fn publish(&self, work: &str, path: &Path) -> Result<String, Failure> {
        let slug = work_slug(work);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(Failure::missing)?;
        let key = format!("audio/{slug}/{name}");
        let auth = Some(&self.credentials);
        let ttl = Duration::from_secs(900);
        let head = self.bucket.head_object(auth, &key).sign(ttl);
        let bytes = tokio::fs::metadata(path)
            .await
            .map_err(|_| Failure::missing())?
            .len();
        let status = self
            .client
            .head(head)
            .send()
            .await
            .map_err(|_| Failure::unavailable())?;
        if status.status().is_success()
            && status
                .headers()
                .get("content-length")
                .and_then(|n| n.to_str().ok()?.parse::<u64>().ok())
                == Some(bytes)
        {
            return Ok(key);
        }
        if status.status() != reqwest::StatusCode::NOT_FOUND {
            return Err(Failure::unavailable());
        }
        let file = tokio::fs::File::open(path)
            .await
            .map_err(|_| Failure::missing())?;
        let url = self.bucket.put_object(auth, &key).sign(ttl);
        let result = self
            .client
            .put(url)
            .header("content-length", bytes)
            .header("content-type", "audio/mpeg")
            .header("cache-control", "private, no-store")
            .header("if-none-match", "*")
            .body(reqwest::Body::from(file))
            .send()
            .await
            .map_err(|_| Failure::unavailable())?;
        if !result.status().is_success()
            && result.status() != reqwest::StatusCode::PRECONDITION_FAILED
        {
            return Err(Failure::unavailable());
        }
        Ok(key)
    }
    pub fn redirect(&self, key: &str, method: &Method) -> Response {
        let ttl = Duration::from_secs(3600);
        let auth = Some(&self.credentials);
        let url = if method == Method::HEAD {
            self.bucket.head_object(auth, key).sign(ttl)
        } else {
            self.bucket.get_object(auth, key).sign(ttl)
        };
        Redirect::temporary(url.as_str()).into_response()
    }
}

pub(super) fn work_slug(work: &str) -> String {
    work.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

#[cfg(test)]
pub(super) fn fixture(bucket: Bucket, credentials: Credentials) -> Storage {
    Storage {
        bucket,
        credentials,
        client: reqwest::Client::new(),
    }
}
