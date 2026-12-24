use std::fmt;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME, GetLastError};
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};

use crate::i18n::{self, UiLocale};

pub const CREDENTIAL_TARGET_NAME: &str = "azure-translator-tool/azure_api_key";
const CREDENTIAL_USER_NAME: &str = "azure-translator-tool";

pub trait CredentialStore: Send + Sync {
    fn get_api_key_locale(&self, locale: UiLocale) -> Result<Option<String>, String>;
    fn set_api_key_locale(&self, key: &str, locale: UiLocale) -> Result<(), String>;
    fn delete_api_key_locale(&self, locale: UiLocale) -> Result<(), String>;

    #[cfg_attr(not(test), allow(dead_code))]
    fn get_api_key(&self) -> Result<Option<String>, String> {
        self.get_api_key_locale(UiLocale::Ja)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn set_api_key(&self, key: &str) -> Result<(), String> {
        self.set_api_key_locale(key, UiLocale::Ja)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn delete_api_key(&self) -> Result<(), String> {
        self.delete_api_key_locale(UiLocale::Ja)
    }
}

fn encode_utf16_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct CredGuard(*mut CREDENTIALW);

impl Drop for CredGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by `CredReadW` and must be released via `CredFree`.
            unsafe {
                CredFree(self.0.cast());
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WinCredStore;

impl WinCredStore {
    pub fn new() -> Self {
        Self
    }
}

impl CredentialStore for WinCredStore {
    fn get_api_key_locale(&self, locale: UiLocale) -> Result<Option<String>, String> {
        let target_u16 = encode_utf16_null(CREDENTIAL_TARGET_NAME);
        let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();

        // SAFETY: `target_u16` is null-terminated UTF-16 and `cred_ptr` is a valid out-pointer.
        let ok = unsafe { CredReadW(target_u16.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 {
            // SAFETY: Retrieves thread-local Win32 error immediately after failed `CredReadW`.
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err(i18n::format_cred_win32_read_err(err, locale));
        }

        let guard = CredGuard(cred_ptr);
        if guard.0.is_null() {
            return Ok(None);
        }

        // SAFETY: `guard.0` is non-null and points to a valid `CREDENTIALW` until `guard` drops.
        let cred = unsafe { &*guard.0 };
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            return Ok(None);
        }

        // SAFETY: `CredentialBlob` is non-null and valid for `CredentialBlobSize` bytes.
        let raw_bytes = unsafe {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
        };
        let decoded = String::from_utf8(raw_bytes.to_vec())
            .map_err(|_| i18n::cred_utf8_decode_err(locale).to_string())?;
        let trimmed = decoded.trim().to_string();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed))
        }
    }

    fn set_api_key_locale(&self, key: &str, locale: UiLocale) -> Result<(), String> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err(i18n::cred_empty_key_err(locale).to_string());
        }

        let mut target_u16 = encode_utf16_null(CREDENTIAL_TARGET_NAME);
        let mut user_u16 = encode_utf16_null(CREDENTIAL_USER_NAME);
        let mut blob = trimmed.as_bytes().to_vec();
        let blob_size = u32::try_from(blob.len())
            .map_err(|_| i18n::cred_size_overflow_err(locale).to_string())?;

        let cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target_u16.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: blob_size,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: user_u16.as_mut_ptr(),
        };

        // SAFETY: `cred` references live buffers (`target_u16`, `user_u16`, `blob`) for the duration of `CredWriteW`.
        let ok = unsafe { CredWriteW(&cred, 0) };
        if ok == 0 {
            // SAFETY: Retrieves thread-local Win32 error immediately after failed `CredWriteW`.
            let err = unsafe { GetLastError() };
            return Err(i18n::format_cred_win32_write_err(err, locale));
        }

        Ok(())
    }

    fn delete_api_key_locale(&self, locale: UiLocale) -> Result<(), String> {
        let target_u16 = encode_utf16_null(CREDENTIAL_TARGET_NAME);

        // SAFETY: `target_u16` is a valid null-terminated UTF-16 buffer.
        let ok = unsafe { CredDeleteW(target_u16.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            // SAFETY: Retrieves thread-local Win32 error immediately after failed `CredDeleteW`.
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(());
            }
            return Err(i18n::format_cred_win32_delete_err(err, locale));
        }

        Ok(())
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Default)]
pub struct InMemoryCredStore {
    inner: Mutex<Option<String>>,
}

#[cfg_attr(not(test), allow(dead_code))]
impl InMemoryCredStore {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub fn with_key(key: &str) -> Self {
        let store = Self::new();
        let _ = store.set_api_key(key);
        store
    }
}

impl fmt::Debug for InMemoryCredStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let has_key = self
            .inner
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false);
        f.debug_struct("InMemoryCredStore")
            .field("has_key", &has_key)
            .finish()
    }
}

impl CredentialStore for InMemoryCredStore {
    fn get_api_key_locale(&self, locale: UiLocale) -> Result<Option<String>, String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| i18n::cred_in_memory_lock_err(locale).to_string())?;
        Ok(guard.clone())
    }

    fn set_api_key_locale(&self, key: &str, locale: UiLocale) -> Result<(), String> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err(i18n::cred_empty_key_err(locale).to_string());
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| i18n::cred_in_memory_lock_err(locale).to_string())?;
        *guard = Some(trimmed.to_string());
        Ok(())
    }

    fn delete_api_key_locale(&self, locale: UiLocale) -> Result<(), String> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| i18n::cred_in_memory_lock_err(locale).to_string())?;
        *guard = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_cred_store_round_trip() {
        let store = InMemoryCredStore::new();
        assert_eq!(store.get_api_key().unwrap(), None);

        store.set_api_key("  test-key-12345  ").unwrap();
        assert_eq!(
            store.get_api_key().unwrap(),
            Some("test-key-12345".to_string())
        );

        store.set_api_key("updated-key-67890").unwrap();
        assert_eq!(
            store.get_api_key().unwrap(),
            Some("updated-key-67890".to_string())
        );

        store.delete_api_key().unwrap();
        assert_eq!(store.get_api_key().unwrap(), None);

        // Deleting an absent key must be idempotent.
        store.delete_api_key().unwrap();
        assert_eq!(store.get_api_key().unwrap(), None);
    }

    #[test]
    fn empty_or_whitespace_key_is_rejected() {
        let store = InMemoryCredStore::new();
        assert!(store.set_api_key("").is_err());
        assert!(store.set_api_key("   \t\r\n  ").is_err());
        assert_eq!(store.get_api_key().unwrap(), None);
    }

    #[test]
    fn debug_format_never_leaks_stored_key() {
        let secret = "SUPER_SECRET_AZURE_KEY_DO_NOT_PRINT";
        let store = InMemoryCredStore::with_key(secret);
        let debug_str = format!("{store:?}");
        assert!(!debug_str.contains(secret));
        assert!(debug_str.contains("has_key: true"));
    }
}
