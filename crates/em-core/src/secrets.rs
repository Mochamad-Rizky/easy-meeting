//! API key storage (macOS Keychain) and masking for display.

use parking_lot::Mutex;

pub trait SecretStore: Send + Sync {
    fn get(&self) -> anyhow::Result<Option<String>>;
    fn set(&self, value: &str) -> anyhow::Result<()>;
    fn delete(&self) -> anyhow::Result<()>;
}

pub struct KeychainSecret {
    service: String,
    account: String,
}

impl KeychainSecret {
    pub fn gemini() -> Self {
        Self { service: "easy-meeting".into(), account: "gemini_api_key".into() }
    }

    fn entry(&self) -> anyhow::Result<keyring::Entry> {
        Ok(keyring::Entry::new(&self.service, &self.account)?)
    }
}

impl SecretStore for KeychainSecret {
    fn get(&self) -> anyhow::Result<Option<String>> {
        match self.entry()?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, value: &str) -> anyhow::Result<()> {
        Ok(self.entry()?.set_password(value)?)
    }

    fn delete(&self) -> anyhow::Result<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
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

    #[test]
    #[ignore]
    fn keychain_reads_existing_entry() {
        let k = KeychainSecret::gemini().get().unwrap().expect("entry exists");
        assert!(k.len() > 20);
    }
}
