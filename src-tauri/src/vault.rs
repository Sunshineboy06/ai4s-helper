//! Cross-platform local credential vault:
//! - Windows: Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`), stored inline as `dpapi:<hex>`.
//! - macOS:   Native macOS Keychain via `/usr/bin/security`, stored as hex payload with `keychain:<slot>` marker.

const DPAPI_PREFIX: &str = "dpapi:";
#[cfg(target_os = "macos")]
const KEYCHAIN_PREFIX: &str = "keychain:";
#[cfg(target_os = "macos")]
const KEYCHAIN_SERVICE: &str = "cn.edu.hfut.ai4s-helper";

pub fn protect_secret(slot: &str, plain: &str) -> Result<String, String> {
    if plain.is_empty() {
        return Ok(String::new());
    }
    #[cfg(target_os = "windows")]
    {
        let _ = slot;
        let encrypted = dpapi_protect(plain.as_bytes())?;
        Ok(format!("{DPAPI_PREFIX}{}", hex_encode(&encrypted)))
    }
    #[cfg(target_os = "macos")]
    {
        let encoded = hex_encode(plain.as_bytes());
        let status = std::process::Command::new("/usr/bin/security")
            .args([
                "add-generic-password",
                "-U",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                slot,
                "-w",
                &encoded,
            ])
            .status()
            .map_err(|e| format!("调用 macOS 钥匙串失败: {e}"))?;
        if !status.success() {
            return Err("写入 macOS 钥匙串失败，请在系统弹窗中允许访问钥匙串".to_string());
        }
        Ok(format!("{KEYCHAIN_PREFIX}{slot}"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = slot;
        Ok(plain.to_string())
    }
}

pub fn unprotect_secret(slot: &str, stored: &str) -> Result<String, String> {
    if stored.is_empty() {
        return Ok(String::new());
    }

    #[cfg(target_os = "windows")]
    {
        let _ = slot;
        let Some(hex_body) = stored.strip_prefix(DPAPI_PREFIX) else {
            return Ok(stored.to_string());
        };
        let bytes = hex_decode(hex_body)?;
        let plain = dpapi_unprotect(&bytes)?;
        String::from_utf8(plain).map_err(|_| "凭据解密后编码无效".to_string())
    }

    #[cfg(target_os = "macos")]
    {
        let Some(key_slot) = stored.strip_prefix(KEYCHAIN_PREFIX) else {
            if stored.starts_with(DPAPI_PREFIX) {
                return Err("无法在 macOS 上解密 Windows 凭据".to_string());
            }
            return Ok(stored.to_string());
        };
        let account = if key_slot.is_empty() { slot } else { key_slot };
        let output = std::process::Command::new("/usr/bin/security")
            .args([
                "find-generic-password",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                account,
                "-w",
            ])
            .output()
            .map_err(|e| format!("读取 macOS 钥匙串失败: {e}"))?;
        if !output.status.success() {
            return Err("未在 macOS 钥匙串中找到对应凭据".to_string());
        }
        let hex_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let bytes = hex_decode(&hex_str)?;
        String::from_utf8(bytes).map_err(|_| "macOS 钥匙串数据解码无效".to_string())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = slot;
        Ok(stored.to_string())
    }
}

pub fn delete_secret(slot: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/security")
            .args([
                "delete-generic-password",
                "-s",
                KEYCHAIN_SERVICE,
                "-a",
                slot,
            ])
            .status();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = slot;
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("加密数据长度无效".to_string());
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = from_hex_digit(pair[0])?;
        let lo = from_hex_digit(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn from_hex_digit(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err("加密数据包含非法字符".to_string()),
    }
}

#[cfg(target_os = "windows")]
mod win_dpapi {
    use std::ffi::c_void;
    use std::ptr;

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let input = DataBlob {
            cb_data: plain.len() as u32,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("Windows DPAPI 加密失败".to_string());
        }
        let result =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        Ok(result)
    }

    pub fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        let input = DataBlob {
            cb_data: cipher.len() as u32,
            pb_data: cipher.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("Windows DPAPI 解密失败".to_string());
        }
        let result =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        Ok(result)
    }
}

#[cfg(target_os = "windows")]
use win_dpapi::{dpapi_protect, dpapi_unprotect};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_works() {
        let secret = "2024210001::P@ssw0rd!中文";
        let protected = protect_secret("test_slot", secret).expect("protect");
        #[cfg(target_os = "windows")]
        {
            assert!(protected.starts_with(DPAPI_PREFIX));
            assert!(!protected.contains("P@ssw0rd"));
        }
        let restored = unprotect_secret("test_slot", &protected).expect("unprotect");
        assert_eq!(restored, secret);
        delete_secret("test_slot");
    }
}
