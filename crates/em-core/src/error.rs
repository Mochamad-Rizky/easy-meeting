//! Errors shown to the user: a stable code (translated by the UI) plus technical detail.
//!
//! The backend never sends user-facing sentences; the UI maps `code` to text in the
//! user's language and shows `detail` behind a "Details" disclosure (UI spec §7.3).

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    UnsupportedLanguage,
    AudioOpen,
    MicFailed,
    MicMissing,
    /// The macOS input device is the virtual mic itself (feedback loop).
    InputIsVirtualMic,
    MicFormatUnsupported,
    MicNotActive,
    VirtualMicLost,
    SessionStart,
    HelperStopped,
    HelperError,
    TranslateFailed,
    VoiceRecordingTooShort,
    VoiceRecordingTooLong,
    VoiceSaveFailed,
    VoiceRejected,
    VoiceNotReady,
    VoiceUvMissing,
    VoiceEngineStart,
    VoiceEngineStopped,
    VoiceTestFailed,
    /// A voice model could not be downloaded.
    VoiceModelDownload,
    /// A voice model or the engine packages could not be removed.
    VoiceModelRemove,
    ExportFailed,
    /// The provider rejected the API key (401/403).
    ProviderAuth,
    /// Rate limit or quota exhausted (429).
    ProviderQuota,
    /// No connection, DNS failure, TLS error, or 5xx.
    ProviderNetwork,
    ProviderTimeout,
    /// The provider answered with something we could not use.
    ProviderBadResponse,
    ProviderUnsupportedLang,
    /// No API key or required setting (model, voice, URL) for this provider.
    ProviderNotConfigured,
    /// A request to a host outside the provider's allowlist was refused (NFR-S10).
    ProviderHostBlocked,
    SecretStore,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub detail: String,
}

impl AppError {
    pub fn new(code: ErrorCode, detail: impl fmt::Display) -> Self {
        Self { code, detail: detail.to_string() }
    }

    pub fn code(code: ErrorCode) -> Self {
        Self { code, detail: String::new() }
    }

    /// Keep an `AppError` carried inside `anyhow`, otherwise wrap with `fallback`.
    pub fn from_anyhow(e: &anyhow::Error, fallback: ErrorCode) -> Self {
        e.downcast_ref::<AppError>().cloned().unwrap_or_else(|| Self::new(fallback, format!("{e:#}")))
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{:?}", self.code)
        } else {
            write!(f, "{:?}: {}", self.code, self.detail)
        }
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;

/// `.or_code(ErrorCode::X)` on any displayable error.
pub trait OrCode<T> {
    fn or_code(self, code: ErrorCode) -> AppResult<T>;
}

impl<T, E: fmt::Display> OrCode<T> for Result<T, E> {
    fn or_code(self, code: ErrorCode) -> AppResult<T> {
        self.map_err(|e| AppError::new(code, e))
    }
}

impl<T> OrCode<T> for Option<T> {
    fn or_code(self, code: ErrorCode) -> AppResult<T> {
        self.ok_or(AppError::code(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_code_and_detail() {
        let e = AppError::new(ErrorCode::VoiceUvMissing, "not on PATH");
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"code":"VOICE_UV_MISSING","detail":"not on PATH"}"#);
    }

    #[test]
    fn from_anyhow_keeps_inner_code() {
        let inner = anyhow::Error::new(AppError::new(ErrorCode::InputIsVirtualMic, "BlackHole 2ch"));
        assert_eq!(AppError::from_anyhow(&inner, ErrorCode::AudioOpen).code, ErrorCode::InputIsVirtualMic);
        let other = anyhow::anyhow!("device busy");
        let e = AppError::from_anyhow(&other, ErrorCode::AudioOpen);
        assert_eq!((e.code, e.detail.as_str()), (ErrorCode::AudioOpen, "device busy"));
    }

    #[test]
    fn or_code_wraps_errors_and_none() {
        let r: Result<(), &str> = Err("boom");
        assert_eq!(r.or_code(ErrorCode::ExportFailed).unwrap_err(), AppError::new(ErrorCode::ExportFailed, "boom"));
        assert_eq!(None::<u8>.or_code(ErrorCode::MicNotActive).unwrap_err().code, ErrorCode::MicNotActive);
    }
}
