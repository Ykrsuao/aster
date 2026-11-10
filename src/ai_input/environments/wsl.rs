//! 读取 Windows 已登记的 WSL 发行版，不启动子进程或 Linux 实例。

#[cfg(not(target_os = "windows"))]
pub(super) fn installed() -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

#[cfg(target_os = "windows")]
pub(super) fn installed() -> Result<Vec<String>, String> {
    native::installed().map_err(|_| "无法读取 WSL 环境".to_owned())
}

#[cfg(target_os = "windows")]
mod native {
    use windows::core::{w, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        RRF_RT_REG_SZ,
    };

    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // 仅关闭本模块成功打开的句柄，预定义的 HKCU 不归这里所有。
            unsafe { _ = RegCloseKey(self.0) };
        }
    }

    pub(super) fn installed() -> windows::core::Result<Vec<String>> {
        let mut handle = HKEY::default();
        // 路径是 Windows 的当前用户 WSL 登记位置；以只读权限打开。
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Lxss"),
                None,
                KEY_READ,
                &mut handle,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(Vec::new());
        }
        status.ok()?;
        let key = Key(handle);
        let mut names = Vec::new();
        for index in 0.. {
            // 注册表子键名称上限为 255 个字符，末尾额外留一个空字符。
            let mut subkey = [0_u16; 256];
            let mut length = subkey.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    Some(PWSTR(subkey.as_mut_ptr())),
                    &mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            status.ok()?;
            let mut byte_count = 0;
            let status = unsafe {
                RegGetValueW(
                    key.0,
                    PCWSTR(subkey.as_ptr()),
                    w!("DistributionName"),
                    RRF_RT_REG_SZ,
                    None,
                    None,
                    Some(&mut byte_count),
                )
            };
            // 安装与卸载可以和枚举并发；已移除的条目直接略过。
            if status == ERROR_FILE_NOT_FOUND {
                continue;
            }
            status.ok()?;
            let mut value = vec![0_u16; byte_count as usize / 2 + 1];
            unsafe {
                RegGetValueW(
                    key.0,
                    PCWSTR(subkey.as_ptr()),
                    w!("DistributionName"),
                    RRF_RT_REG_SZ,
                    None,
                    Some(value.as_mut_ptr().cast()),
                    Some(&mut byte_count),
                )
                .ok()?;
            }
            let length = value
                .iter()
                .position(|value| *value == 0)
                .unwrap_or(value.len());
            let name = String::from_utf16_lossy(&value[..length]);
            if !name.trim().is_empty() {
                names.push(name);
            }
        }
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
        Ok(names)
    }
}
