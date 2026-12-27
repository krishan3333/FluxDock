//! Encrypts for the user's own Windows account.

use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    },
};

use crate::utils::Result;

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    }
}

/// Copies what Windows allocated, and gives it back.
fn take(output: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if output.pbData.is_null() {
        return Vec::new();
    }
    unsafe {
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        data
    }
}

pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        CryptProtectData(
            &blob(data),
            PCWSTR::null(),
            None,
            None,
            None,
            flags,
            &mut output,
        )?
    };
    Ok(take(output))
}

pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe { CryptUnprotectData(&blob(data), None, None, None, None, flags, &mut output)? };
    Ok(take(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_undamaged_data_comes_back() {
        let secret = b"something pinned";
        let mut data = protect(secret).unwrap();
        assert!(!data.windows(secret.len()).any(|part| part == secret));
        assert_eq!(unprotect(&data).unwrap(), secret);
        let middle = data.len() / 2;
        data[middle] ^= 1;
        assert!(unprotect(&data).is_err());
    }
}
