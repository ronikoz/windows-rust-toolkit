use sha2::{Digest, Sha256};
use windows_sys::Win32::Security::Credentials::*;
use zeroize::{Zeroize, Zeroizing};

type Result<T> = std::result::Result<T, &'static str>;

pub fn target(
    protocol: &str,
    host: &str,
    port: u16,
    user: &str,
    pin: &str,
    production: bool,
) -> Vec<u16> {
    let mut h = Sha256::new();
    for part in [
        protocol,
        &host.to_ascii_lowercase(),
        &port.to_string(),
        user,
        pin,
        &production.to_string(),
    ] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    let digest = h
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    super::wide(&format!("RemoteManager/v1/{digest}"))
}

pub fn save(key: &mut [u16], user: &str, pass: &str) -> Result<()> {
    assert_eq!(key.last(), Some(&0));
    if pass.is_empty() || pass.len() > 2560 {
        return Err("Enter a password to save.");
    }
    let mut username = super::wide(user);
    let mut bytes = Zeroizing::new(pass.as_bytes().to_vec());
    unsafe {
        let c = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: key.as_mut_ptr(),
            UserName: username.as_mut_ptr(),
            CredentialBlob: bytes.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..std::mem::zeroed()
        };
        if CredWriteW(&c, 0) == 0 {
            return Err("Windows could not save this password.");
        }
    }
    Ok(())
}

pub fn read(key: &[u16]) -> Result<Zeroizing<String>> {
    assert_eq!(key.last(), Some(&0));
    unsafe {
        let mut ptr = std::ptr::null_mut();
        if CredReadW(key.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return Err("No accessible saved password for this account and destination. Enter one to connect.");
        }
        let c = &*ptr;
        let result = if c.CredentialBlob.is_null() || !(1..=2560).contains(&c.CredentialBlobSize) {
            None
        } else {
            let bytes =
                std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize);
            let value = std::str::from_utf8(bytes)
                .ok()
                .filter(|s| !s.contains('\0'))
                .map(|s| Zeroizing::new(s.to_owned()));
            bytes.zeroize();
            value
        };
        CredFree(ptr.cast());
        result.ok_or("Invalid saved password. Save a replacement.")
    }
}
pub fn forget(key: &[u16]) -> Result<()> {
    assert_eq!(key.last(), Some(&0));
    if unsafe { CredDeleteW(key.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        return Err("No saved password removed. Check the account and destination.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_targets() {
        let k = |u, p, prod| target("SSH", "host", 22, u, p, prod);
        let a = k("a", "bc", false);
        assert_ne!(a, k("ab", "c", false));
        assert_ne!(a, k("a", "bc", true));
        assert_ne!(a, k("a", "bd", false));
        assert_ne!(a, target("RDP", "host", 22, "a", "bc", false));
        assert_ne!(a, target("SSH", "other", 22, "a", "bc", false));
        assert_ne!(a, target("SSH", "host", 23, "a", "bc", false));
    }
    #[test]
    #[ignore = "writes a disposable Windows credential"]
    fn temporary_roundtrip() {
        let mut key = target(
            "TEST",
            "example.invalid",
            1,
            &format!("{:?}", std::time::SystemTime::now()),
            "",
            false,
        );
        assert!(read(&key).is_err());
        save(&mut key, "fixture", "temporary").unwrap();
        save(&mut key, "fixture", "test-✓").unwrap();
        let result = read(&key);
        forget(&key).unwrap();
        assert_eq!(result.unwrap().as_str(), "test-✓");
        assert!(read(&key).is_err());
    }
}
