// Mock Stremio upstream for tests. It answers manifest, stream and meta
// requests from canned JSON and never touches the network, so no test can
// claim a real addon answer. The manifest document passes through the real
// validator, exactly as a fetched one would.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::stremio::client::{validate_manifest, ValidatedManifest};
use crate::stremio::service::StremioUpstream;

#[derive(Debug, Clone)]
pub struct MockStremioUpstream {
    manifest_json: Value,
    streams_json: Value,
    meta_json: Value,
    manifest_fails: bool,
    calls: std::sync::Arc<Mutex<Vec<String>>>,
}

impl MockStremioUpstream {
    pub fn new(manifest_json: Value, streams_json: Value) -> Self {
        Self {
            manifest_json,
            streams_json,
            meta_json: serde_json::json!({}),
            manifest_fails: false,
            calls: std::sync::Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_meta(mut self, meta_json: Value) -> Self {
        self.meta_json = meta_json;
        self
    }

    pub fn with_manifest_failure(mut self) -> Self {
        self.manifest_fails = true;
        self
    }

    /// One label per upstream call, in order: manifest, streams or meta.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("calls lock").clone()
    }
}

impl StremioUpstream for MockStremioUpstream {
    fn fetch_manifest(
        &self,
        _url: &str,
        _version: &str,
    ) -> Pin<Box<dyn Future<Output = AppResult<ValidatedManifest>> + Send + '_>> {
        self.calls
            .lock()
            .expect("calls lock")
            .push("manifest".to_string());
        let fails = self.manifest_fails;
        let json = self.manifest_json.clone();
        Box::pin(async move {
            if fails {
                return Err(AppError::extension_invalid(
                    "That addon did not return a manifest.",
                ));
            }
            let raw = serde_json::to_string(&json)
                .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
            validate_manifest(&json, &raw)
        })
    }

    fn fetch_streams(
        &self,
        _base: &str,
        _stremio_type: &str,
        _video_id: &str,
        _version: &str,
    ) -> Pin<Box<dyn Future<Output = AppResult<Value>> + Send + '_>> {
        self.calls
            .lock()
            .expect("calls lock")
            .push("streams".to_string());
        let json = self.streams_json.clone();
        Box::pin(async move { Ok(json) })
    }

    fn fetch_meta(
        &self,
        _base: &str,
        _stremio_type: &str,
        _item_id: &str,
        _version: &str,
    ) -> Pin<Box<dyn Future<Output = AppResult<Value>> + Send + '_>> {
        self.calls
            .lock()
            .expect("calls lock")
            .push("meta".to_string());
        let json = self.meta_json.clone();
        Box::pin(async move { Ok(json) })
    }
}
