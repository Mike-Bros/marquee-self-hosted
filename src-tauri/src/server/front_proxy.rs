// Front proxy trust. One front proxy signs the user in and forwards the
// request with a Remote-User subject. The app trusts that subject only when
// the request also carries proof from that proxy: the shared secret header
// configured on both sides. Without a configured secret, without the proof,
// with a mismatched proof, or without a subject, the request is rejected.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};

pub const FRONT_PROXY_SECRET_ENV: &str = "FRONT_PROXY_SHARED_SECRET";
pub const PROOF_HEADER: &str = "x-marquee-proxy-proof";
pub const REMOTE_USER_HEADER: &str = "remote-user";
const MAX_SUBJECT_LEN: usize = 256;

#[derive(Debug, Clone)]
pub struct FrontProxyConfig {
    proof_digest: Option<[u8; 32]>,
}

impl FrontProxyConfig {
    pub fn from_secret(secret: Option<String>) -> Self {
        let proof_digest = secret
            .filter(|value| !value.trim().is_empty())
            .map(|value| digest_of(value.as_bytes()));
        Self { proof_digest }
    }

    pub fn from_env() -> Self {
        Self::from_secret(std::env::var(FRONT_PROXY_SECRET_ENV).ok())
    }

    pub fn is_unconfigured(&self) -> bool {
        self.proof_digest.is_none()
    }

    /// Return the authenticated Remote-User subject, or reject the request.
    pub fn authorize(&self, headers: &HeaderMap) -> AppResult<String> {
        let expected = self.proof_digest.ok_or_else(AppError::unauthorized)?;
        let presented = header_value(headers, PROOF_HEADER).ok_or_else(AppError::unauthorized)?;
        if !digests_match(&expected, &digest_of(presented.as_bytes())) {
            return Err(AppError::unauthorized());
        }
        let subject =
            header_value(headers, REMOTE_USER_HEADER).ok_or_else(AppError::unauthorized)?;
        let subject = subject.trim();
        if subject.is_empty()
            || subject.len() > MAX_SUBJECT_LEN
            || subject.chars().any(|character| character.is_control())
        {
            return Err(AppError::unauthorized());
        }
        Ok(subject.to_string())
    }
}

/// The authenticated user subject read from Remote-User, carried to handlers
/// as a request extension by the middleware below.
#[derive(Debug, Clone)]
pub struct RemoteUser(pub String);

pub async fn require_front_proxy(
    State(config): State<FrontProxyConfig>,
    mut request: Request,
    next: Next,
) -> Response {
    match config.authorize(request.headers()) {
        Ok(subject) => {
            request.extensions_mut().insert(RemoteUser(subject));
            next.run(request).await
        }
        Err(error) => (StatusCode::UNAUTHORIZED, Json(error)).into_response(),
    }
}

fn header_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name)?.to_str().ok().map(str::to_string)
}

fn digest_of(value: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(value);
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn digests_match(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    for index in 0..32 {
        diff |= left[index] ^ right[index];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use axum::routing::get;
    use axum::{Extension, Router};
    use tower::ServiceExt;

    const TEST_PROOF: &str = "test-proxy-proof-value";

    fn config() -> FrontProxyConfig {
        FrontProxyConfig::from_secret(Some(TEST_PROOF.to_string()))
    }

    fn headers_with(proof: Option<&str>, subject: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(value) = proof {
            headers.insert(PROOF_HEADER, value.parse().expect("proof header"));
        }
        if let Some(value) = subject {
            headers.insert(REMOTE_USER_HEADER, value.parse().expect("subject header"));
        }
        headers
    }

    #[test]
    fn valid_proof_and_subject_are_accepted() {
        let subject = config()
            .authorize(&headers_with(Some(TEST_PROOF), Some("alice")))
            .expect("accepted");
        assert_eq!(subject, "alice");
    }

    #[test]
    fn missing_proof_is_rejected() {
        assert!(config()
            .authorize(&headers_with(None, Some("alice")))
            .is_err());
    }

    #[test]
    fn wrong_proof_is_rejected() {
        assert!(config()
            .authorize(&headers_with(Some("wrong proof"), Some("alice")))
            .is_err());
    }

    #[test]
    fn missing_subject_is_rejected() {
        assert!(config()
            .authorize(&headers_with(Some(TEST_PROOF), None))
            .is_err());
    }

    #[test]
    fn blank_subject_is_rejected() {
        assert!(config()
            .authorize(&headers_with(Some(TEST_PROOF), Some("   ")))
            .is_err());
    }

    #[test]
    fn unconfigured_proxy_fails_closed() {
        let unconfigured = FrontProxyConfig::from_secret(None);
        assert!(unconfigured.is_unconfigured());
        assert!(unconfigured
            .authorize(&headers_with(Some(TEST_PROOF), Some("alice")))
            .is_err());
        let empty = FrontProxyConfig::from_secret(Some("   ".to_string()));
        assert!(empty.is_unconfigured());
    }

    async fn protected_router() -> Router {
        Router::new()
            .route(
                "/who",
                get(|Extension(user): Extension<RemoteUser>| async move { user.0 }),
            )
            .layer(axum::middleware::from_fn_with_state(
                config(),
                require_front_proxy,
            ))
    }

    fn who_request(proof: Option<&str>, subject: Option<&str>) -> HttpRequest<Body> {
        let mut builder = HttpRequest::builder().uri("/who");
        if let Some(value) = proof {
            builder = builder.header(PROOF_HEADER, value);
        }
        if let Some(value) = subject {
            builder = builder.header(REMOTE_USER_HEADER, value);
        }
        builder.body(Body::empty()).expect("request")
    }

    #[tokio::test]
    async fn middleware_passes_the_subject_to_the_handler() {
        let response = protected_router()
            .await
            .oneshot(who_request(Some(TEST_PROOF), Some("alice")))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        assert_eq!(bytes.as_ref(), b"alice");
    }

    #[tokio::test]
    async fn middleware_rejects_a_request_without_proof() {
        let response = protected_router()
            .await
            .oneshot(who_request(None, Some("alice")))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        let text = String::from_utf8_lossy(bytes.as_ref());
        assert!(text.contains("UNAUTHORIZED"), "unexpected body: {text}");
    }

    #[tokio::test]
    async fn middleware_rejects_a_request_without_a_subject() {
        let response = protected_router()
            .await
            .oneshot(who_request(Some(TEST_PROOF), None))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
