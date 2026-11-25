//! API key storage (private file) and masking for display.

use std::path::PathBuf;

use parking_lot::Mutex;

pub trait SecretStore: Send + Sync {
    fn get(&self) -> anyhow::Result<Option<String>>;
    fn set(&self, value: &str) -> anyhow::Result<()>;
    fn delete(&self) -> anyhow::Result<()>;
}

/// API key in a plain file readable only by the user (mode 0600).
/// Chosen over the Keychain at the owner's request: Keychain access prompts
/// reappear on every development rebuild.
pub struct FileSecret {
    path: PathBuf,
}

impl FileSecret {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl SecretStore for FileSecret {
    fn get(&self) -> anyhow::Result<Option<String>> {
        match std::fs::read_to_string(&self.path) {
            Ok(v) => {
                let v = v.trim();
                Ok((!v.is_empty()).then(|| v.to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, value: &str) -> anyhow::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Write a private temp file, then rename, so the key is never world-readable
        // and a crash cannot leave a half-written key behind.
        let tmp = self.path.with_extension("tmp");
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(value.trim().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    fn delete(&self) -> anyhow::Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// In-memory store for tests.
#[derive(Default)]
pub struct MemorySecret(pub Mutex<Option<String>>);

impl SecretStore for MemorySecret {
    fn get(&self) -> anyhow::Result<Option<String>> {
        Ok(self.0.lock().clone())
    }
    fn set(&self, value: &str) -> anyhow::Result<()> {
        *self.0.lock() = Some(value.to_string());
        Ok(())
    }
    fn delete(&self) -> anyhow::Result<()> {
        *self.0.lock() = None;
        Ok(())
    }
}

/// First 6 chars + "…" + last 3; anything shorter than 12 chars is fully hidden.
pub fn mask(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() < 12 {
        return "••••".into();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 3..].iter().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_roundtrip() {
        let s = MemorySecret::default();
        assert_eq!(s.get().unwrap(), None);
        s.set("abc").unwrap();
        assert_eq!(s.get().unwrap().as_deref(), Some("abc"));
        s.delete().unwrap();
        assert_eq!(s.get().unwrap(), None);
    }

    #[test]
    fn mask_long() {
        assert_eq!(mask("FAKEKEY1234567890xyz"), "FAKEKE…xyz");
    }

    #[test]
    fn mask_short() {
        assert_eq!(mask("short"), "••••");
        assert_eq!(mask("12345678901"), "••••");
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("em-secret-{}-{name}", std::process::id())).join("gemini_api_key")
    }

    #[test]
    fn file_missing_is_none() {
        let s = FileSecret::new(temp_path("missing"));
        assert_eq!(s.get().unwrap(), None);
    }

    #[test]
    fn file_roundtrip_trims_and_deletes() {
        let path = temp_path("roundtrip");
        let s = FileSecret::new(path.clone());
        s.set("  abc123  \n").unwrap();
        assert_eq!(s.get().unwrap().as_deref(), Some("abc123"));
        s.delete().unwrap();
        assert_eq!(s.get().unwrap(), None);
        s.delete().unwrap(); // deleting twice is fine
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn file_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp_path("perm");
        FileSecret::new(path.clone()).set("k").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn empty_file_is_none() {
        let path = temp_path("empty");
        let s = FileSecret::new(path.clone());
        s.set("x").unwrap();
        std::fs::write(&path, "  \n").unwrap();
        assert_eq!(s.get().unwrap(), None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
