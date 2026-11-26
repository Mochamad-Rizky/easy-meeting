//! Shared HTTP plumbing for cloud providers: host allowlist, timeouts, error mapping.

use std::time::Duration;

use super::Endpoint;
use crate::error::{AppError, AppResult, ErrorCode};

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .https_only(false)
        .user_agent(concat!("EasyMeeting/", env!("CARGO_PKG_VERSION")))
        .build()
        .unwrap_or_default()
}

/// Refuse any URL whose host is not on the endpoint's allowlist (NFR-S10).
/// Cloud providers must use HTTPS; plain HTTP is only allowed to the local machine.
pub fn check_url(ep: &Endpoint, url: &str) -> AppResult<()> {
    let parsed = reqwest::Url::parse(url).map_err(|e| AppError::new(ErrorCode::ProviderHostBlocked, e))?;
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    let local = host == "localhost" || host == "127.0.0.1";
    if !ep.allowed_hosts.iter().any(|h| h == &host) {
        return Err(AppError::new(ErrorCode::ProviderHostBlocked, host));
    }
    if parsed.scheme() != "https" && !local {
        return Err(AppError::new(ErrorCode::ProviderHostBlocked, format!("{host}: HTTPS required")));
    }
    Ok(())
}

/// Map a transport error to a stable code.
pub fn transport_error(e: reqwest::Error) -> AppError {
    let code = if e.is_timeout() { ErrorCode::ProviderTimeout } else { ErrorCode::ProviderNetwork };
    // Never include the URL: some providers carry the key in the query string.
    AppError::new(code, e.without_url())
}

/// Map an HTTP status (and a short, key-free body excerpt) to a stable code.
pub fn status_error(status: reqwest::StatusCode, body: &str) -> AppError {
    let code = match status.as_u16() {
        401 | 403 => ErrorCode::ProviderAuth,
        402 | 429 => ErrorCode::ProviderQuota,
        408 | 504 => ErrorCode::ProviderTimeout,
        400 | 404 | 422 => ErrorCode::ProviderBadResponse,
        _ => ErrorCode::ProviderNetwork,
    };
    let excerpt: String = body.chars().take(300).collect();
    AppError::new(code, format!("HTTP {}: {}", status.as_u16(), excerpt.trim()))
}

/// Send, then return the response if 2xx, otherwise a mapped error.
pub async fn send(req: reqwest::RequestBuilder) -> AppResult<reqwest::Response> {
    let resp = req.send().await.map_err(transport_error)?;
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    Err(status_error(status, &body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Api;

    fn ep(hosts: &[&str]) -> Endpoint {
        Endpoint {
            id: "x".into(),
            name: "X".into(),
            api: Api::OpenAiCompatible,
            base_url: String::new(),
            allowed_hosts: hosts.iter().map(|h| h.to_string()).collect(),
            key: None,
            mt_model: String::new(),
            tts_model: String::new(),
            tts_voice: String::new(),
            s2s_model: String::new(),
        }
    }

    #[test]
    fn only_allowlisted_https_hosts() {
        let e = ep(&["api.openai.com", "127.0.0.1"]);
        assert!(check_url(&e, "https://api.openai.com/v1/chat/completions").is_ok());
        assert!(check_url(&e, "http://127.0.0.1:9/v1").is_ok());
        assert_eq!(check_url(&e, "http://api.openai.com/v1").unwrap_err().code, ErrorCode::ProviderHostBlocked);
        assert_eq!(
            check_url(&e, "https://api.openai.com.evil.io/v1").unwrap_err().code,
            ErrorCode::ProviderHostBlocked
        );
        assert!(check_url(&e, "not a url").is_err());
    }

    #[test]
    fn statuses_map_to_codes() {
        use reqwest::StatusCode as S;
        assert_eq!(status_error(S::UNAUTHORIZED, "").code, ErrorCode::ProviderAuth);
        assert_eq!(status_error(S::FORBIDDEN, "").code, ErrorCode::ProviderAuth);
        assert_eq!(status_error(S::TOO_MANY_REQUESTS, "").code, ErrorCode::ProviderQuota);
        assert_eq!(status_error(S::BAD_GATEWAY, "").code, ErrorCode::ProviderNetwork);
        assert_eq!(status_error(S::BAD_REQUEST, &"x".repeat(1000)).detail.len(), "HTTP 400: ".len() + 300);
    }
}
