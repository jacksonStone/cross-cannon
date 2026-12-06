//! Read-only listener catalog. The small receipts survive release changes and
//! are installed after DSP output has been verified and uploaded to S3.
use super::{cache::valid_id, jobs::Record, storage::work_slug, Failure};
use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Json, Router,
};
use rusty_s3::{Bucket, Credentials, S3Action};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Recording {
    chapter: String,
    version: String,
    work: String,
    units: Vec<String>,
    total: usize,
    complete: Option<String>,
}

#[derive(Default)]
struct Index {
    chapters: BTreeMap<(String, String), Recording>,
    keys: BTreeMap<String, String>,
}
impl Index {
    fn insert(&mut self, recording: Recording) {
        for id in &recording.units {
            self.keys
                .insert(id.clone(), format!("audio/{}/{}.mp3", recording.work, id));
        }
        if let Some(id) = &recording.complete {
            self.keys.insert(
                id.clone(),
                format!("audio/{}/{}.chapter.mp3", recording.work, id),
            );
        }
        self.chapters.insert(
            (recording.chapter.clone(), recording.version.clone()),
            recording,
        );
    }
}

pub(super) struct Published {
    dir: Option<PathBuf>,
    index: RwLock<Index>,
    signer: Option<(Bucket, Credentials)>,
}
impl Published {
    pub fn open() -> anyhow::Result<Self> {
        let dir = std::env::var_os("CROSS_CANON_NARRATION_CACHE_DIR")
            .map(|p| PathBuf::from(p).join("published"));
        let mut index = Index::default();
        if let Some(dir) = dir.as_ref().filter(|dir| dir.is_dir()) {
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "json") {
                    let recording: Recording = serde_json::from_slice(&fs::read(path)?)?;
                    anyhow::ensure!(
                        recording
                            .units
                            .iter()
                            .chain(recording.complete.iter())
                            .all(|id| valid_id(id))
                            && work_slug(&recording.work) == recording.work,
                        "Invalid published audio receipt"
                    );
                    index.insert(recording);
                }
            }
        }
        Ok(Self {
            dir,
            index: RwLock::new(index),
            signer: crate::audio::signing_config(),
        })
    }
    pub fn save(
        &self,
        work: &str,
        r: &Record,
        count: usize,
        complete: bool,
    ) -> Result<(), Failure> {
        let dir = self.dir.as_ref().ok_or_else(Failure::unavailable)?;
        let mut index = self.index.write().map_err(|_| Failure::unavailable())?;
        let key = (r.chapter.clone(), r.version.clone());
        if index.chapters.get(&key).is_some_and(|old| {
            old.units.starts_with(&r.units[..count])
                && (old.complete.as_deref() == Some(&r.id)
                    || (!complete && old.units.len() >= count))
        }) {
            return Ok(());
        }
        let record = Recording {
            chapter: r.chapter.clone(),
            version: r.version.clone(),
            work: work_slug(work),
            units: r.units[..count].to_vec(),
            total: r.units.len(),
            complete: complete.then(|| r.id.clone()),
        };
        fs::create_dir_all(dir).map_err(|_| Failure::unavailable())?;
        let file = super::cache::hash(&serde_json::to_vec(&key).unwrap());
        let temporary = dir.join(format!("{file}.tmp"));
        fs::write(
            &temporary,
            serde_json::to_vec(&record).map_err(|_| Failure::unavailable())?,
        )
        .map_err(|_| Failure::unavailable())?;
        fs::rename(temporary, dir.join(format!("{file}.json")))
            .map_err(|_| Failure::unavailable())?;
        index.insert(record);
        Ok(())
    }
    pub fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route("/api/recordings", get(catalog))
            .route("/api/recordings/{id}", get(media))
            .with_state(self)
    }
}
async fn catalog(State(s): State<Arc<Published>>) -> Response {
    let Ok(index) = s.index.read() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    Json(index.chapters.values().collect::<Vec<_>>()).into_response()
}
async fn media(
    State(s): State<Arc<Published>>,
    Path(id): Path<String>,
    method: Method,
) -> Response {
    let Ok(index) = s.index.read() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some(key) = index.keys.get(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((bucket, creds)) = &s.signer else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let ttl = Duration::from_secs(3600);
    let url = if method == Method::HEAD {
        bucket.head_object(Some(creds), key).sign(ttl)
    } else {
        bucket.get_object(Some(creds), key).sign(ttl)
    };
    let mut response = Redirect::temporary(url.as_str()).into_response();
    response
        .headers_mut()
        .insert("cache-control", "private, no-store".parse().unwrap());
    response
}

#[cfg(test)]
pub(super) fn fixture(path: PathBuf, signer: (Bucket, Credentials)) -> Arc<Published> {
    Arc::new(Published {
        dir: Some(path),
        index: Default::default(),
        signer: Some(signer),
    })
}
