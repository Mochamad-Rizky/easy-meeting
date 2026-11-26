//! API keys for cloud providers (FR-PRV-4).
//!
//! Signed release builds use the macOS Keychain. Unsigned development builds change
//! their code signature on every rebuild, which makes the Keychain prompt again and
//! again, so debug builds use an owner-only file instead (see CONTRIBUTING.md).
//! Keys are never logged, serialized into settings, or sent to the UI.

use std::path::PathBuf;

use crate::error::{AppError, AppResult, ErrorCode, OrCode};

pub const KEYCHAIN_SERVICE: &str = "dev.easymeeting.app";

pub trait SecretStore: Send + Sync {
    fn get(&self, provider: &str) -> Option<String>;
    fn set(&self, provider: &str, key: &str) -> AppResult<()>;
    fn delete(&self, provider: &str) -> AppResult<()>;
}

/// Provider ids are short ASCII identifiers; anything else is refused.
fn valid_id(provider: &str) -> AppResult<()> {
    let ok =
        !provider.is_empty() && provider.len() <= 40 && provider.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(AppError::new(ErrorCode::SecretStore, "invalid provider id"))
    }
}

#[cfg(target_os = "macos")]
pub struct KeychainStore;

#[cfg(target_os = "macos")]
impl SecretStore for KeychainStore {
    fn get(&self, provider: &str) -> Option<String> {
        valid_id(provider).ok()?;
        let bytes = security_framework::passwords::get_generic_password(KEYCHAIN_SERVICE, provider).ok()?;
        String::from_utf8(bytes).ok().filter(|s| !s.is_empty())
    }

    fn set(&self, provider: &str, key: &str) -> AppResult<()> {
        valid_id(provider)?;
        security_framework::passwords::set_generic_password(KEYCHAIN_SERVICE, provider, key.trim().as_bytes())
            .or_code(ErrorCode::SecretStore)
    }

    fn delete(&self, provider: &str) -> AppResult<()> {
        valid_id(provider)?;
        match security_framework::passwords::delete_generic_password(KEYCHAIN_SERVICE, provider) {
            Ok(()) => Ok(()),
            // errSecItemNotFound: already gone.
            Err(e) if e.code() == -25300 => Ok(()),
            Err(e) => Err(AppError::new(ErrorCode::SecretStore, e)),
        }
    }
}

/// One owner-only (0600) file per provider inside a 0700 folder. Development builds only.
pub struct FileStore {
    dir: PathBuf,
}

impl FileStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, provider: &str) -> PathBuf {
        self.dir.join(format!("{provider}.key"))
    }
}

impl SecretStore for FileStore {
    fn get(&self, provider: &str) -> Option<String> {
        valid_id(provider).ok()?;
        std::fs::read_to_string(self.path(provider)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    fn set(&self, provider: &str, key: &str) -> AppResult<()> {
        use std::io::Write;
        valid_id(provider)?;
        std::fs::create_dir_all(&self.dir).or_code(ErrorCode::SecretStore)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))
                .or_code(ErrorCode::SecretStore)?;
        }
        let tmp = self.dir.join(format!(".{provider}.tmp"));
        {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(&tmp).or_code(ErrorCode::SecretStore)?;
            f.write_all(key.trim().as_bytes()).or_code(ErrorCode::SecretStore)?;
        }
        std::fs::rename(&tmp, self.path(provider)).or_code(ErrorCode::SecretStore)
    }

    fn delete(&self, provider: &str) -> AppResult<()> {
        valid_id(provider)?;
        match std::fs::remove_file(self.path(provider)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AppError::new(ErrorCode::SecretStore, e)),
        }
    }
}

/// Last four characters for display ("··· a1B2"); never more.
pub fn mask(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    if chars.len() < 12 {
        return "···".into();
    }
    format!("··· {}", chars[chars.len() - 4..].iter().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_store_round_trip_is_private() {
        let dir = std::env::temp_dir().join(format!("em-secrets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = FileStore::new(dir.clone());
        assert_eq!(s.get("gemini"), None);
        s.set("gemini", "  AIzaSecret123  ").unwrap();
        assert_eq!(s.get("gemini").as_deref(), Some("AIzaSecret123"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("gemini.key")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        s.delete("gemini").unwrap();
        s.delete("gemini").unwrap();
        assert_eq!(s.get("gemini"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_like_ids() {
        let s = FileStore::new(std::env::temp_dir());
        assert!(s.set("../evil", "x").is_err());
        assert!(s.set("", "x").is_err());
        assert_eq!(s.get("a/b"), None);
    }

    #[test]
    fn mask_shows_only_last_four() {
        assert_eq!(mask("sk-proj-abcdefghijklmnop"), "··· mnop");
        assert_eq!(mask("short"), "···");
    }
}
