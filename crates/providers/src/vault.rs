use std::ptr::null_mut;
use windows_sys::Win32::Security::Credentials::*;
pub struct Vault(String);
impl Vault {
    pub(super) fn profile(target: &str) -> Self {
        Self(format!("fi.hexel.research/provider/{target}"))
    }
    pub fn brave() -> Self {
        Self("fi.hexel.research/brave".into())
    }
    pub fn tavily() -> Self {
        Self("fi.hexel.research/tavily".into())
    }
    /// The OpenRouter key for the image model. Also suits a text model that does not have a key of its own (`Profile::key`).
    pub fn pictures() -> Self {
        Self("fi.hexel.research/openrouter-pictures".into())
    }
    pub fn deepseek() -> Self {
        Self("fi.hexel.research/deepseek".into())
    }
    #[cfg(test)]
    pub(super) fn name(&self) -> &str {
        &self.0
    }
    fn target(&self) -> Vec<u16> {
        self.0.encode_utf16().chain([0]).collect()
    }
    pub fn set(&self, secret: &str) -> Result<(), &'static str> {
        if !secret.is_ascii()
            || secret.trim() != secret
            || secret.is_empty()
            || secret.len() > 1024
            || secret.chars().any(|c| c.is_control())
        {
            return Err("Virheellinen avain");
        }
        let mut name = self.target();
        let mut bytes = secret.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: name.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // Windows copies the input before returning, both buffers live through the call.
        if unsafe { CredWriteW(&cred, 0) } == 0 {
            return Err("Tallennus epäonnistui");
        }
        Ok(())
    }
    pub fn delete(&self) -> Result<(), &'static str> {
        if unsafe { CredDeleteW(self.target().as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            return Err("Poisto epäonnistui");
        }
        Ok(())
    }
    pub fn exists(&self) -> bool {
        self.read().is_ok()
    }
    /// This key, or the other one if this has not been saved.
    pub(super) fn or(self, other: Self) -> Self {
        if self.exists() { self } else { other }
    }
    pub(super) fn read(&self) -> Result<String, &'static str> {
        let mut ptr = null_mut();
        if unsafe { CredReadW(self.target().as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) } == 0 {
            return Err("Avain puuttuu");
        }
        // Only copy an allocated non-empty blob, then release the system allocation once.
        let bytes = unsafe {
            let cred = &*ptr;
            let copy = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                vec![]
            } else {
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
                    .to_vec()
            };
            CredFree(ptr.cast());
            copy
        };
        String::from_utf8(bytes).map_err(|_| "Virheellinen avain")
    }
    #[cfg(test)]
    pub fn temporary() -> Self {
        Self(format!(
            "fi.hexel.research/test/{}/{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        ))
    }
}
