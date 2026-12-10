use zeroize::Zeroizing;

use crate::agents::vaults::Vault;

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{CString, c_char};

    use zeroize::Zeroizing;

    use crate::agents::vaults::Vault;

    unsafe extern "C" {
        fn host_vault_unlock_save(
            vault: *const c_char,
            profile: *const c_char,
            password: *const c_char,
        ) -> bool;
        fn host_vault_unlock_read(
            vault: *const c_char,
            profile: *const c_char,
            out: *mut c_char,
            capacity: usize,
        ) -> usize;
    }

    fn names(vault: Vault, profile: &str) -> Option<(CString, CString)> {
        Some((
            CString::new(vault.name()).ok()?,
            CString::new(profile).ok()?,
        ))
    }

    pub fn save(vault: Vault, profile: &str, password: &str) -> bool {
        let Some((vault, profile)) = names(vault, profile) else {
            return false;
        };
        let Ok(password) = CString::new(password) else {
            return false;
        };
        let password = Zeroizing::new(password.into_bytes_with_nul());
        unsafe {
            host_vault_unlock_save(vault.as_ptr(), profile.as_ptr(), password.as_ptr().cast())
        }
    }

    pub fn read(vault: Vault, profile: &str) -> Option<Zeroizing<String>> {
        let (vault, profile) = names(vault, profile)?;
        let length = unsafe {
            host_vault_unlock_read(vault.as_ptr(), profile.as_ptr(), std::ptr::null_mut(), 0)
        };
        if length == 0 {
            return None;
        }
        let mut out = Zeroizing::new(vec![0u8; length + 1]);
        let read = unsafe {
            host_vault_unlock_read(
                vault.as_ptr(),
                profile.as_ptr(),
                out.as_mut_ptr().cast(),
                out.len(),
            )
        };
        if read != length {
            return None;
        }
        out.truncate(length);
        String::from_utf8(std::mem::take(&mut *out))
            .ok()
            .map(Zeroizing::new)
    }
}

pub fn kept_here() -> bool {
    cfg!(target_os = "macos")
}

pub fn save(vault: Vault, profile: &str, password: &str) -> bool {
    #[cfg(target_os = "macos")]
    return mac::save(vault, profile, password);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (vault, profile, password);
        false
    }
}

pub fn read(vault: Vault, profile: &str) -> Option<Zeroizing<String>> {
    #[cfg(target_os = "macos")]
    return mac::read(vault, profile);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (vault, profile);
        None
    }
}

pub fn saved(vault: Vault, profile: &str) -> bool {
    read(vault, profile).is_some()
}
