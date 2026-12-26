use super::model::*;
use serde::Serialize;
use std::{
    ffi::c_void,
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*, NetworkManagement::WNet::*, Networking::WinHttp::*, Security::Credentials::*,
    Storage::FileSystem::{GetLogicalDrives, FILE_ATTRIBUTE_REPARSE_POINT},
    System::Services::*,
    UI::Shell::ShellExecuteW,
    UI::WindowsAndMessaging::SW_SHOWNORMAL,
};
use winreg::{
    enums::{RegType, HKEY_CURRENT_USER},
    RegKey, RegValue,
};
use zeroize::Zeroizing;

pub const PROJECT_URL: &str = "https://github.com/Lovest20018/webdav-drive";

pub fn open_project_url() -> Res<()> {
    let op = wide("open");
    let url = wide(PROJECT_URL);
    let ret = unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            url.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if ret <= 32 {
        return Err("无法打开默认浏览器".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum StartupSnapshot {
    Absent,
    Present { reg_type: RegType, bytes: Vec<u8> },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupInfo {
    pub registered: bool,
    pub path_matches: bool,
    pub minimized: bool,
    pub command: String,
    pub read_error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub dir: String,
    pub bytes: u64,
    pub clearable: bool,
    pub truncated: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebClientInfo {
    pub state: String,
    pub start_type: String,
    pub detail: String,
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn last() -> String {
    io::Error::last_os_error().to_string()
}
fn check(ok: i32) -> Res<()> {
    if ok == 0 {
        Err(last())
    } else {
        Ok(())
    }
}
fn status(code: u32) -> Res<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32).to_string())
    }
}

pub enum SecretLookup {
    Found(Zeroizing<String>),
    NotFound,
    Error(String),
}

pub fn secret_by_key(cred_key: &str) -> Res<Zeroizing<Vec<u16>>> {
    unsafe {
        let mut raw = null_mut();
        if CredReadW(wide(cred_key).as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) == 0 {
            let err = GetLastError();
            if err == ERROR_NOT_FOUND {
                return Err("未找到已保存的密码，请编辑服务器重新保存".into());
            }
            return Err(format!(
                "读取 Windows 凭据失败：{}",
                io::Error::from_raw_os_error(err as i32)
            ));
        }
        let c = &*raw;
        let mut data = Zeroizing::new(Vec::new());
        if c.CredentialBlobSize > 0 {
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            data.extend(
                bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]])),
            );
        }
        CredFree(raw.cast());
        if data.is_empty() {
            return Err("密码为空".into());
        }
        data.push(0);
        Ok(data)
    }
}
pub fn lookup_secret_string_by_key(cred_key: &str) -> SecretLookup {
    unsafe {
        let mut raw = null_mut();
        if CredReadW(wide(cred_key).as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) == 0 {
            let err = GetLastError();
            if err == ERROR_NOT_FOUND {
                return SecretLookup::NotFound;
            }
            return SecretLookup::Error(io::Error::from_raw_os_error(err as i32).to_string());
        }
        let c = &*raw;
        let mut data = Zeroizing::new(Vec::new());
        if c.CredentialBlobSize > 0 {
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            data.extend(
                bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]])),
            );
        }
        CredFree(raw.cast());
        if data.is_empty() {
            return SecretLookup::Error("凭据内容为空".into());
        }
        match String::from_utf16(&data) {
            Ok(s) => SecretLookup::Found(Zeroizing::new(s)),
            Err(_) => SecretLookup::Error("凭据编码无效".into()),
        }
    }
}
pub fn secret_string_by_key(cred_key: &str) -> Res<Zeroizing<String>> {
    match lookup_secret_string_by_key(cred_key) {
        SecretLookup::Found(s) => Ok(s),
        SecretLookup::NotFound => Err("未找到已保存的密码，请编辑服务器重新保存".into()),
        SecretLookup::Error(e) => Err(format!("读取 Windows 凭据失败：{e}")),
    }
}
pub fn store_by_key(cred_key: &str, username: &str, password: &str) -> Res<()> {
    if password.is_empty() || password.contains('\0') {
        return Err("请输入有效密码".into());
    }
    if password.encode_utf16().count() * 2 > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err("密码过长，无法保存到 Windows 凭据管理器".into());
    }
    let mut data = Zeroizing::new(wide(password));
    let key = wide(cred_key);
    let user = wide(username);
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: key.as_ptr().cast_mut(),
        UserName: user.as_ptr().cast_mut(),
        CredentialBlob: data.as_mut_ptr().cast(),
        CredentialBlobSize: ((data.len() - 1) * 2) as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { check(CredWriteW(&cred, 0)) }
}
pub fn forget_by_key(cred_key: &str) -> Res<()> {
    unsafe {
        if CredDeleteW(wide(cred_key).as_ptr(), CRED_TYPE_GENERIC, 0) == 0
            && GetLastError() != ERROR_NOT_FOUND
        {
            return Err(last());
        }
    }
    Ok(())
}
pub fn secret(p: &ResolvedMount) -> Res<Zeroizing<Vec<u16>>> {
    secret_by_key(p.key())
}
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "WebDAVDrive3";

pub fn startup_command(minimized: bool) -> Res<String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let flag = if minimized { "--tray" } else { "--autostart" };
    Ok(format!("\"{}\" {flag}", exe.display()))
}
pub fn startup(enabled: bool, minimized: bool) -> Res<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_SUBKEY)
        .map_err(|e| e.to_string())?;
    if enabled {
        let cmd = startup_command(minimized)?;
        key.set_value(RUN_VALUE, &cmd)
    } else {
        match key.delete_value(RUN_VALUE) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            v => v,
        }
    }
    .map_err(|e| e.to_string())
}
pub fn read_startup_snapshot() -> Res<StartupSnapshot> {
    let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_SUBKEY) {
        Ok(k) => k,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(StartupSnapshot::Absent),
        Err(e) => return Err(e.to_string()),
    };
    match key.get_raw_value(RUN_VALUE) {
        Ok(val) => Ok(StartupSnapshot::Present {
            reg_type: val.vtype,
            bytes: val.bytes,
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(StartupSnapshot::Absent),
        Err(e) => Err(e.to_string()),
    }
}
pub fn restore_startup_snapshot(snap: &StartupSnapshot) -> Res<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_SUBKEY)
        .map_err(|e| e.to_string())?;
    match snap {
        StartupSnapshot::Absent => match key.delete_value(RUN_VALUE) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            v => v.map_err(|e| e.to_string()),
        },
        StartupSnapshot::Present { reg_type, bytes } => key
            .set_raw_value(
                RUN_VALUE,
                &RegValue {
                    vtype: reg_type.clone(),
                    bytes: bytes.clone(),
                },
            )
            .map_err(|e| e.to_string()),
    }
}
fn parse_startup_command(cmd: &str) -> (String, Vec<String>) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }
    let (exe, rest) = if let Some(after_open) = trimmed.strip_prefix('"') {
        if let Some(end) = after_open.find('"') {
            (&after_open[..end], &after_open[end + 1..])
        } else {
            (after_open, "")
        }
    } else if let Some(idx) = trimmed.find(char::is_whitespace) {
        (&trimmed[..idx], &trimmed[idx..])
    } else {
        (trimmed, "")
    };
    let args = rest
        .split_whitespace()
        .map(|s| s.trim_matches('"').to_owned())
        .collect();
    (exe.trim().to_owned(), args)
}
fn normalize_win_path(raw: &str) -> String {
    let p = Path::new(raw);
    let resolved = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut s = resolved.to_string_lossy().replace('/', "\\");
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_owned();
    }
    s.trim_end_matches('\\').to_lowercase()
}
pub fn startup_info() -> StartupInfo {
    let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_SUBKEY) {
        Ok(k) => k,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return StartupInfo {
                registered: false,
                path_matches: true,
                minimized: true,
                command: String::new(),
                read_error: None,
            };
        }
        Err(e) => {
            return StartupInfo {
                registered: false,
                path_matches: false,
                minimized: true,
                command: String::new(),
                read_error: Some(format!("无法读取 Windows 启动项：{e}")),
            };
        }
    };
    let command = match key.get_value::<String, _>(RUN_VALUE) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return StartupInfo {
                registered: false,
                path_matches: true,
                minimized: true,
                command: String::new(),
                read_error: None,
            };
        }
        Err(e) => {
            return StartupInfo {
                registered: false,
                path_matches: false,
                minimized: true,
                command: String::new(),
                read_error: Some(format!("无法读取 WebDAVDrive3 启动项：{e}")),
            };
        }
    };
    let (registered_exe, args) = parse_startup_command(&command);
    if registered_exe.is_empty() {
        return StartupInfo {
            registered: false,
            path_matches: true,
            minimized: true,
            command: String::new(),
            read_error: None,
        };
    }
    let minimized = args.iter().any(|a| a.eq_ignore_ascii_case("--tray"));
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path_matches =
        !exe.is_empty() && normalize_win_path(&registered_exe) == normalize_win_path(&exe);
    StartupInfo {
        registered: true,
        path_matches,
        minimized,
        command,
        read_error: None,
    }
}

// Only explicit WebView2 disk/shader cache subdirectories are measured and cleared.
const CACHE_SUBDIRS: &[&[&str]] = &[
    &["Default", "Cache"],
    &["Default", "Code Cache"],
    &["Default", "GPUCache"],
    &["Default", "DawnGraphiteCache"],
    &["Default", "DawnWebGPUCache"],
    &["ShaderCache"],
    &["GrShaderCache"],
    &["GraphiteDawnCache"],
];
const MAX_CACHE_DEPTH: usize = 16;
const MAX_CACHE_ENTRIES: usize = 50_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CacheStats {
    bytes: u64,
    truncated: bool,
    read_errors: usize,
}

fn is_reparse_point(path: &Path) -> Res<Option<bool>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some((meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("无法读取路径属性（{}）：{e}", path.display())),
    }
}
/// Validates every path component from `base` through `parts` against reparse points.
/// Returns `Ok(None)` if any intermediate or final component does not exist or is not a directory.
/// Never returns a partial/intermediate directory path.
fn resolve_safe_existing_dir(base: &Path, parts: &[&str]) -> Res<Option<PathBuf>> {
    match is_reparse_point(base)? {
        None => return Ok(None),
        Some(true) => return Err("检测到符号链接或目录联接，已拒绝操作以保护数据安全".into()),
        Some(false) => {}
    }
    let mut cur = base.to_path_buf();
    for part in parts {
        cur.push(part);
        match fs::symlink_metadata(&cur) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("无法访问目录（{}）：{e}", cur.display())),
            Ok(meta) => {
                if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                    return Err("缓存路径包含符号链接或目录联接，已拒绝清理".into());
                }
                if !meta.is_dir() {
                    return Ok(None);
                }
            }
        }
    }
    Ok(Some(cur))
}
fn default_webview_root() -> Res<(PathBuf, bool)> {
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
        return Err("检测到自定义 WebView2 数据目录（WEBVIEW2_USER_DATA_FOLDER），为防止误删已禁用自动清理".into());
    }
    let local = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| "未找到 LOCALAPPDATA 目录".to_string())?,
    );
    let full = local.join("com.webdavdrive.desktop").join("EBWebView");
    match resolve_safe_existing_dir(&local, &["com.webdavdrive.desktop", "EBWebView"])? {
        Some(verified) => Ok((verified, true)),
        None => Ok((full, false)),
    }
}
fn walk_size_bounded(path: &Path, depth: usize, visited: &mut usize, stats: &mut CacheStats) {
    if depth > MAX_CACHE_DEPTH {
        stats.truncated = true;
        return;
    }
    if *visited >= MAX_CACHE_ENTRIES {
        stats.truncated = true;
        return;
    }
    match is_reparse_point(path) {
        Ok(Some(false)) => {}
        Ok(_) => return,
        Err(_) => {
            stats.read_errors += 1;
            return;
        }
    }
    let entries = match fs::read_dir(path) {
        Ok(e) => e,
        Err(_) => {
            stats.read_errors += 1;
            return;
        }
    };
    for entry in entries {
        if *visited >= MAX_CACHE_ENTRIES {
            stats.truncated = true;
            break;
        }
        *visited += 1;
        let Ok(entry) = entry else {
            stats.read_errors += 1;
            continue;
        };
        let p = entry.path();
        let meta = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => {
                stats.read_errors += 1;
                continue;
            }
        };
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            continue;
        }
        if meta.is_dir() {
            walk_size_bounded(&p, depth + 1, visited, stats);
        } else if meta.is_file() {
            stats.bytes = stats.bytes.saturating_add(meta.len());
        }
    }
}
fn cache_size_in(root: &Path) -> Res<CacheStats> {
    match is_reparse_point(root)? {
        None => return Ok(CacheStats::default()),
        Some(true) => return Err("缓存根目录为符号链接或目录联接，已拒绝访问".into()),
        Some(false) => {}
    }
    let mut stats = CacheStats::default();
    let mut visited = 0usize;
    for sub in CACHE_SUBDIRS {
        if let Some(target) = resolve_safe_existing_dir(root, sub)? {
            walk_size_bounded(&target, 0, &mut visited, &mut stats);
        }
    }
    Ok(stats)
}
pub fn inspect_cache() -> CacheInfo {
    match default_webview_root() {
        Err(reason) => {
            let dir = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER")
                .map(|v| PathBuf::from(v).to_string_lossy().into_owned())
                .unwrap_or_default();
            CacheInfo {
                dir,
                bytes: 0,
                clearable: false,
                truncated: false,
                reason,
            }
        }
        Ok((root, exists)) => {
            if !exists {
                return CacheInfo {
                    dir: root.to_string_lossy().into_owned(),
                    bytes: 0,
                    clearable: true,
                    truncated: false,
                    reason: String::new(),
                };
            }
            match cache_size_in(&root) {
                Ok(stats) => CacheInfo {
                    dir: root.to_string_lossy().into_owned(),
                    bytes: stats.bytes,
                    clearable: true,
                    truncated: stats.truncated,
                    reason: String::new(),
                },
                Err(reason) => CacheInfo {
                    dir: root.to_string_lossy().into_owned(),
                    bytes: 0,
                    clearable: false,
                    truncated: false,
                    reason,
                },
            }
        }
    }
}
fn remove_tree_best_effort(
    path: &Path,
    depth: usize,
    visited: &mut usize,
    failed: &mut usize,
    truncated: &mut bool,
) {
    if depth > MAX_CACHE_DEPTH || *visited >= MAX_CACHE_ENTRIES {
        *truncated = true;
        return;
    }
    if !matches!(is_reparse_point(path), Ok(Some(false))) {
        return;
    }
    let entries = match fs::read_dir(path) {
        Ok(e) => e,
        Err(_) => {
            *failed += 1;
            return;
        }
    };
    for entry in entries {
        if *visited >= MAX_CACHE_ENTRIES {
            *truncated = true;
            break;
        }
        *visited += 1;
        let Ok(entry) = entry else {
            *failed += 1;
            continue;
        };
        let p = entry.path();
        let meta = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => {
                *failed += 1;
                continue;
            }
        };
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            continue;
        }
        if meta.is_dir() {
            remove_tree_best_effort(&p, depth + 1, visited, failed, truncated);
            if fs::remove_dir(&p).is_err() {
                *failed += 1;
            }
        } else if fs::remove_file(&p).is_err() {
            *failed += 1;
        }
    }
}
fn clear_cache_targets_in(root: &Path) -> Res<String> {
    match is_reparse_point(root)? {
        None => return Ok("WebView2 磁盘缓存已为空".into()),
        Some(true) => return Err("缓存根目录为符号链接或目录联接，已拒绝清理".into()),
        Some(false) => {}
    }
    let before = cache_size_in(root)?;
    let mut visited = 0usize;
    let mut failed = 0usize;
    let mut truncated = false;
    for sub in CACHE_SUBDIRS {
        if let Some(target) = resolve_safe_existing_dir(root, sub)? {
            remove_tree_best_effort(&target, 0, &mut visited, &mut failed, &mut truncated);
            let _ = fs::remove_dir(&target);
        }
    }
    match cache_size_in(root) {
        Ok(after) => {
            let freed_mb = before.bytes.saturating_sub(after.bytes) as f64 / (1024.0 * 1024.0);
            if truncated || after.truncated {
                Ok(format!(
                    "已清理部分 WebView2 磁盘缓存（文件数较多，释放约 {freed_mb:.1} MB，可再次清理）"
                ))
            } else if failed > 0 || after.read_errors > 0 {
                Ok(format!(
                    "已清理部分 WebView2 磁盘缓存（释放约 {freed_mb:.1} MB，仍有 {} 项占用或读取受限）",
                    failed + after.read_errors
                ))
            } else if after.bytes > 0 {
                Ok(format!(
                    "已清理部分 WebView2 磁盘缓存（释放约 {freed_mb:.1} MB，仍有残留缓存待下次清理）"
                ))
            } else {
                Ok(format!(
                    "已清理 WebView2 磁盘缓存（释放约 {freed_mb:.1} MB）"
                ))
            }
        }
        Err(e) => Ok(format!(
            "已执行 WebView2 磁盘缓存清理，但无法复核剩余大小（{e}）"
        )),
    }
}
pub fn clear_cache_dir() -> Res<String> {
    let (root, exists) = default_webview_root()?;
    if !exists {
        return Ok("WebView2 磁盘缓存已为空".into());
    }
    clear_cache_targets_in(&root)
}
fn letter(p: &ResolvedMount) -> Vec<u16> {
    wide(&format!("{}:", p.drive))
}
pub fn used() -> u32 {
    unsafe { GetLogicalDrives() }
}
// The Windows host and WebClient marker ignore case. WebDAV path segments do not.
fn same_target(actual: &str, expected: &str) -> bool {
    let mut a = actual.trim_end_matches('\\').split('\\');
    let mut b = expected.trim_end_matches('\\').split('\\');
    // UNC has two leading separators, followed by the host and DavWWWRoot.
    for _ in 0..4 {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(y) => {}
            _ => return false,
        }
    }
    a.eq(b)
}

pub fn state(p: &ResolvedMount) -> Res<&'static str> {
    let expected = p.target()?;
    let local = letter(p);
    let mut small = [0u16; 512];
    let mut len = small.len() as u32;
    let mut result = unsafe { WNetGetConnectionW(local.as_ptr(), small.as_mut_ptr(), &mut len) };
    let mut large;
    let buf: &[u16] = if result == ERROR_MORE_DATA && len <= 32768 {
        large = vec![0u16; len as usize];
        result = unsafe { WNetGetConnectionW(local.as_ptr(), large.as_mut_ptr(), &mut len) };
        &large
    } else {
        &small
    };
    match result {
        0 | ERROR_CONNECTION_UNAVAIL => {
            let remote = String::from_utf16_lossy(
                &buf[..buf.iter().position(|b| *b == 0).unwrap_or(buf.len())],
            );
            if !same_target(&remote, &expected) {
                return Ok("occupied");
            }
            Ok(if result == 0 { "online" } else { "stale" })
        }
        ERROR_NOT_CONNECTED | ERROR_BAD_DEVICE | ERROR_NO_NETWORK => {
            let drives = used();
            if drives == 0 {
                return Err(last());
            }
            Ok(if drives & (1 << (p.drive.as_bytes()[0] - b'A')) != 0 {
                "occupied"
            } else {
                "offline"
            })
        }
        _ => Err(io::Error::from_raw_os_error(result as i32).to_string()),
    }
}
fn cancel_flags(kind: &str, cleanup: bool) -> Res<Option<u32>> {
    match (kind, cleanup) {
        ("offline", _) => Ok(None),
        ("online", false) => Ok(Some(0)),
        ("stale", true) => Ok(Some(CONNECT_UPDATE_PROFILE)),
        ("stale", false) => Err("请在更多操作中确认清理旧映射".into()),
        _ => Err("盘符状态或目标已变化，取消断开".into()),
    }
}
pub fn disconnect(p: &ResolvedMount, cleanup: bool) -> Res<()> {
    let Some(flags) = cancel_flags(state(p)?, cleanup)? else {
        return Ok(());
    };
    let code = unsafe { WNetCancelConnection2W(letter(p).as_ptr(), flags, 0) };
    match code {
        ERROR_OPEN_FILES | ERROR_DEVICE_IN_USE => {
            return Err("驱动器正在使用，请关闭相关文件和窗口后重试".into())
        }
        ERROR_NOT_CONNECTED | 0 => {}
        _ => return status(code),
    }
    if matches!(state(p)?, "online" | "stale") {
        return Err("映射仍存在，请刷新后检查 Windows 网络驱动器".into());
    }
    Ok(())
}
fn start_result(code: u32) -> Res<bool> {
    match code {
        // If SCM denies an explicit start, let Windows try on-demand activation via WNet.
        ERROR_ACCESS_DENIED => Ok(true),
        ERROR_SERVICE_ALREADY_RUNNING | 0 => Ok(false),
        ERROR_SERVICE_DISABLED => Err("WebClient 已禁用，请先启用该服务".into()),
        _ => status(code).map(|_| false),
    }
}
fn start_result_explicit(code: u32) -> Res<()> {
    match code {
        ERROR_SERVICE_ALREADY_RUNNING | 0 => Ok(()),
        ERROR_ACCESS_DENIED => Err(
            "当前为普通用户权限，无法直接拉起 WebClient 服务；若服务为手动模式，挂载盘符时 Windows 会尝试按需自动启动"
                .into(),
        ),
        ERROR_SERVICE_DISABLED => Err("WebClient 已禁用，请先在 Windows「服务」中启用".into()),
        _ => status(code),
    }
}
fn query_start_type(service: SC_HANDLE) -> String {
    unsafe {
        let mut needed = 0u32;
        if QueryServiceConfigW(service, null_mut(), 0, &mut needed) == 0
            && GetLastError() != ERROR_INSUFFICIENT_BUFFER
        {
            return "unknown".into();
        }
        if needed == 0 || needed > 65536 {
            return "unknown".into();
        }
        let words = (needed as usize).div_ceil(std::mem::size_of::<usize>());
        let mut buf = vec![0usize; words];
        let cfg = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        if QueryServiceConfigW(service, cfg, needed, &mut needed) == 0 {
            return "unknown".into();
        }
        match (*cfg).dwStartType {
            SERVICE_AUTO_START | SERVICE_BOOT_START | SERVICE_SYSTEM_START => "auto".into(),
            SERVICE_DEMAND_START => "manual".into(),
            SERVICE_DISABLED => "disabled".into(),
            _ => "unknown".into(),
        }
    }
}
pub fn webclient_status() -> WebClientInfo {
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return WebClientInfo {
                state: "unknown".into(),
                start_type: "unknown".into(),
                detail: format!("无法访问服务管理器：{}", last()),
            };
        }
        let name = wide("WebClient");
        let mut service = OpenServiceW(
            scm,
            name.as_ptr(),
            SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG,
        );
        let can_query_config = !service.is_null();
        if service.is_null() {
            service = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        }
        let info = if service.is_null() {
            let err = GetLastError();
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                WebClientInfo {
                    state: "missing".into(),
                    start_type: "unknown".into(),
                    detail: "当前系统未安装 WebClient 服务（部分服务器版 Windows 需先安装桌面体验功能）"
                        .into(),
                }
            } else {
                WebClientInfo {
                    state: "unknown".into(),
                    start_type: "unknown".into(),
                    detail: format!("无法检查 WebClient 服务：{}", io::Error::from_raw_os_error(err as i32)),
                }
            }
        } else {
            let start_type = if can_query_config {
                query_start_type(service)
            } else {
                "unknown".into()
            };
            let mut s = SERVICE_STATUS::default();
            if QueryServiceStatus(service, &mut s) == 0 {
                WebClientInfo {
                    state: "unknown".into(),
                    start_type,
                    detail: format!("无法读取 WebClient 状态：{}", last()),
                }
            } else if start_type == "disabled" && s.dwCurrentState != SERVICE_RUNNING {
                WebClientInfo {
                    state: "disabled".into(),
                    start_type,
                    detail: "WebClient 服务已禁用，请先在 Windows「服务」中改为手动或自动".into(),
                }
            } else {
                match s.dwCurrentState {
                    SERVICE_RUNNING => WebClientInfo {
                        state: "running".into(),
                        start_type,
                        detail: "WebClient 服务运行正常，可挂载 WebDAV 驱动器".into(),
                    },
                    SERVICE_START_PENDING => WebClientInfo {
                        state: "starting".into(),
                        start_type,
                        detail: "WebClient 服务正在启动中…".into(),
                    },
                    SERVICE_STOP_PENDING => WebClientInfo {
                        state: "stopping".into(),
                        start_type,
                        detail: "WebClient 服务正在停止…".into(),
                    },
                    SERVICE_STOPPED => WebClientInfo {
                        state: "stopped".into(),
                        start_type: start_type.clone(),
                        detail: if start_type == "manual" {
                            "当前未运行（按需启动模式），挂载时 Windows 会尝试自动拉起".into()
                        } else {
                            "当前未运行，可点击「尝试启动」检查或拉起服务".into()
                        },
                    },
                    _ => WebClientInfo {
                        state: "unknown".into(),
                        start_type,
                        detail: "WebClient 服务处于过渡状态".into(),
                    },
                }
            }
        };
        if !service.is_null() {
            CloseServiceHandle(service);
        }
        CloseServiceHandle(scm);
        info
    }
}
pub fn start_webclient_explicit() -> Res<WebClientInfo> {
    webclient_inner(false)?;
    Ok(webclient_status())
}
fn webclient() -> Res<()> {
    webclient_inner(true)
}
fn webclient_inner(allow_on_demand_fallback: bool) -> Res<()> {
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(last());
        }
        let name = wide("WebClient");
        let service = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        let result = (|| {
            if service.is_null() {
                return Err(format!("无法访问 WebClient 服务，{}", last()));
            }
            let mut s = SERVICE_STATUS::default();
            let mut attempted = false;
            for _ in 0..30 {
                check(QueryServiceStatus(service, &mut s))?;
                if s.dwCurrentState == SERVICE_RUNNING {
                    return Ok(());
                }
                if !attempted && s.dwCurrentState == SERVICE_STOPPED {
                    attempted = true;
                    let start = OpenServiceW(scm, name.as_ptr(), SERVICE_START);
                    if start.is_null() {
                        let code = GetLastError();
                        if allow_on_demand_fallback {
                            return start_result(code).map(|_| ());
                        }
                        start_result_explicit(code)?;
                        return Ok(());
                    }
                    let code = if StartServiceW(start, 0, null()) == 0 {
                        GetLastError()
                    } else {
                        0
                    };
                    CloseServiceHandle(start);
                    if allow_on_demand_fallback {
                        if start_result(code)? {
                            return Ok(());
                        }
                    } else {
                        start_result_explicit(code)?;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err("WebClient 启动超时".into())
        })();
        if !service.is_null() {
            CloseServiceHandle(service);
        }
        CloseServiceHandle(scm);
        result
    }
}
pub fn connect(p: &ResolvedMount, input: &str) -> Res<()> {
    p.target()?;
    match state(p)? {
        "online" => return Ok(()),
        "occupied" => return Err("盘符已被占用".into()),
        _ => {}
    }
    let pass = if !input.is_empty() && !input.contains('\0') {
        Zeroizing::new(wide(input))
    } else if p.remember {
        secret(p)?
    } else {
        return Err("需要密码".into());
    };
    webclient()?;

    let local = letter(p);
    let remote = wide(&p.target()?);
    let user = wide(&p.username);
    let resource = NETRESOURCEW {
        dwType: RESOURCETYPE_DISK,
        lpLocalName: local.as_ptr().cast_mut(),
        lpRemoteName: remote.as_ptr().cast_mut(),
        ..Default::default()
    };
    let code = unsafe { WNetAddConnection2W(&resource, pass.as_ptr(), user.as_ptr(), 0) };
    if code == ERROR_EXTENDED_ERROR {
        let mut provider = [0u16; 256];
        let mut description = [0u16; 1024];
        let mut detail = 0;
        if unsafe {
            WNetGetLastErrorW(
                &mut detail,
                description.as_mut_ptr(),
                1024,
                provider.as_mut_ptr(),
                256,
            )
        } == 0
            && detail != 0
        {
            return status(detail);
        }
    }
    if code == ERROR_DEVICE_ALREADY_REMEMBERED {
        return Err("Windows 保留了旧映射，请确认目标后清理".into());
    }
    status(code)?;
    if state(p)? != "online" {
        return Err("Windows 尚未确认映射，请刷新状态".into());
    }
    Ok(())
}
struct Http(*mut c_void);
impl Http {
    fn new(p: *mut c_void) -> Res<Self> {
        if p.is_null() {
            Err(last())
        } else {
            Ok(Self(p))
        }
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
pub fn probe_url(raw_url: &str) -> Res<String> {
    let normalized = normalize_base_url(raw_url)?;
    url_to_unc(&normalized)?;
    let u = url::Url::parse(&normalized).map_err(|_| "地址错误")?;
    let req_path = if u.path().is_empty() { "/" } else { u.path() };
    unsafe {
        let session = Http::new(WinHttpOpen(
            wide("WebDAVDrive/3").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 4000, 4000, 5000, 5000))?;
        let host = Http::new(WinHttpConnect(
            session.0,
            wide(u.host_str().unwrap()).as_ptr(),
            u.port_or_known_default().unwrap(),
            0,
        ))?;
        let req = Http::new(WinHttpOpenRequest(
            host.0,
            wide("PROPFIND").as_ptr(),
            wide(req_path).as_ptr(),
            null(),
            null(),
            null(),
            if u.scheme() == "https" {
                WINHTTP_FLAG_SECURE
            } else {
                0
            },
        ))?;
        let flags: u32 = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION;
        check(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&flags as *const u32).cast(),
            4,
        ))?;
        check(WinHttpSendRequest(
            req.0,
            wide("Depth: 0\r\n").as_ptr(),
            u32::MAX,
            null(),
            0,
            0,
            0,
        ))?;
        check(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut code = 0u32;
        let mut size = 4;
        check(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut code as *mut u32).cast(),
            &mut size,
            null_mut(),
        ))?;
        match code {
            207 => Ok("WebDAV 服务可用 · 207".into()),
            401 => Ok("服务器可达，需登录 · 401".into()),
            200 => Ok("服务器可达 · 200，挂载时确认 WebDAV 支持".into()),
            301 | 302 | 307 | 308 => Err(format!(
                "地址发生重定向（{code}），请检查 HTTPS 和目录路径"
            )),
            _ => Err(format!("PROPFIND 返回 HTTP {code}")),
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderItem {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseResult {
    pub path: String,
    pub folders: Vec<FolderItem>,
    pub truncated: bool,
}

fn base64_encode(input: &[u8]) -> Zeroizing<String> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    Zeroizing::new(out)
}

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos + 1..];
        if let Some(semi) = rest.find(';') {
            let entity = &rest[..semi];
            match entity {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    if let Some(ch) = u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                    {
                        out.push(ch);
                    }
                }
                _ if entity.starts_with('#') => {
                    if let Some(ch) = entity[1..].parse::<u32>().ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
            rest = &rest[semi + 1..];
        } else {
            out.push('&');
            break;
        }
    }
    out.push_str(rest);
    out
}

struct XmlFrame {
    raw_qname: String,
    ns: String,
    local: String,
    ns_map: std::collections::HashMap<String, String>,
}

fn parse_xmlns_attrs(attr_str: &str, ns_map: &mut std::collections::HashMap<String, String>) {
    let bytes = attr_str.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let attr_name = &attr_str[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            break;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            break;
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let attr_val = unescape_xml(&attr_str[val_start..i]);
        if i < bytes.len() {
            i += 1;
        }
        if attr_name == "xmlns" {
            ns_map.insert(String::new(), attr_val);
        } else if let Some(prefix) = attr_name.strip_prefix("xmlns:") {
            ns_map.insert(prefix.to_owned(), attr_val);
        }
    }
}

fn resolve_qname(
    raw_name: &str,
    ns_map: &std::collections::HashMap<String, String>,
) -> (String, String) {
    if let Some((prefix, local)) = raw_name.split_once(':') {
        let ns = ns_map.get(prefix).cloned().unwrap_or_default();
        (ns, local.to_ascii_lowercase())
    } else {
        let ns = ns_map.get("").cloned().unwrap_or_default();
        (ns, raw_name.to_ascii_lowercase())
    }
}

fn status_is_200(status_text: &str) -> bool {
    let mut parts = status_text.split_whitespace();
    let Some(proto) = parts.next() else {
        return false;
    };
    let Some(code) = parts.next() else {
        return false;
    };
    proto.to_ascii_uppercase().starts_with("HTTP/") && code == "200"
}

fn is_dav(frame: &XmlFrame, local: &str) -> bool {
    frame.ns.eq_ignore_ascii_case("DAV:") && frame.local == local
}

/// Namespace-aware, stack-tracked WebDAV Multi-Status XML parser (M-04).
/// Validates `DAV:multistatus` root, checks 200-OK `DAV:propstat` blocks for `DAV:collection`,
/// enforces direct-child (`Depth: 1`) filtering, and decodes percent-encoded hrefs exactly once.
fn parse_propfind_folders(
    xml: &str,
    base_url: &str,
    browse_path: &str,
) -> Res<(Vec<FolderItem>, bool)> {
    let (_, base_parts) = parse_and_validate_url(base_url)?;
    let norm_browse = normalize_mount_path(browse_path)?;
    let browse_parts: Vec<String> = norm_browse
        .split('/')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();

    struct ParsedResp {
        href: String,
        is_collection: bool,
    }

    let mut stack: Vec<XmlFrame> = Vec::new();
    let mut saw_root = false;
    let mut root_closed = false;
    let mut root_is_multistatus = false;
    let mut parsed_responses: Vec<ParsedResp> = Vec::new();

    let mut in_response = false;
    let mut cur_href = String::new();
    let mut cur_resp_is_collection = false;

    let mut in_propstat = false;
    let mut cur_propstat_status = String::new();
    let mut cur_propstat_has_collection = false;

    let mut cursor = 0usize;
    let mut token_count = 0usize;
    const MAX_XML_TOKENS: usize = 200_000;

    while cursor < xml.len() {
        token_count += 1;
        if token_count > MAX_XML_TOKENS {
            return Err("WebDAV XML 响应过于复杂，请手动输入目录路径".into());
        }
        let Some(lt_rel) = xml[cursor..].find('<') else {
            // Trailing text outside tags
            if !stack.is_empty() {
                return Err("WebDAV XML 响应不完整".into());
            }
            if root_closed && !xml[cursor..].trim().is_empty() {
                return Err("WebDAV XML 根元素后包含非法内容".into());
            }
            break;
        };
        let text_chunk = &xml[cursor..cursor + lt_rel];
        if root_closed && !text_chunk.trim().is_empty() {
            return Err("WebDAV XML 根元素后包含非法内容".into());
        }
        if !text_chunk.is_empty() && !stack.is_empty() {
            let top = stack.last().unwrap();
            let parent = stack.len().checked_sub(2).and_then(|i| stack.get(i));
            if in_response
                && is_dav(top, "href")
                && parent.is_some_and(|p| is_dav(p, "response"))
            {
                cur_href.push_str(&unescape_xml(text_chunk));
            } else if in_propstat
                && is_dav(top, "status")
                && parent.is_some_and(|p| is_dav(p, "propstat"))
            {
                cur_propstat_status.push_str(&unescape_xml(text_chunk));
            }
        }
        let tag_start = cursor + lt_rel;
        let rest = &xml[tag_start..];

        // Comment <!-- ... -->
        if rest.starts_with("<!--") {
            let Some(end) = rest.find("-->") else {
                return Err("WebDAV XML 注释未闭合".into());
            };
            cursor = tag_start + end + 3;
            continue;
        }
        // CDATA <![CDATA[ ... ]]>
        if rest.starts_with("<![CDATA[") {
            let Some(end) = rest.find("]]>") else {
                return Err("WebDAV XML CDATA 未闭合".into());
            };
            let cdata = &rest[9..end];
            if let Some(top) = stack.last() {
                let parent = stack.len().checked_sub(2).and_then(|i| stack.get(i));
                if in_response
                    && is_dav(top, "href")
                    && parent.is_some_and(|p| is_dav(p, "response"))
                {
                    cur_href.push_str(cdata);
                } else if in_propstat
                    && is_dav(top, "status")
                    && parent.is_some_and(|p| is_dav(p, "propstat"))
                {
                    cur_propstat_status.push_str(cdata);
                }
            }
            cursor = tag_start + end + 3;
            continue;
        }
        // Processing instruction <? ... ?>
        if rest.starts_with("<?") {
            let Some(end) = rest.find("?>") else {
                return Err("WebDAV XML 处理指令未闭合".into());
            };
            cursor = tag_start + end + 2;
            continue;
        }
        // DOCTYPE / declaration <! ... >
        if rest.starts_with("<!") {
            let Some(end) = rest.find('>') else {
                return Err("WebDAV XML 声明未闭合".into());
            };
            cursor = tag_start + end + 1;
            continue;
        }

        // Find end of tag '>' respecting quoted attribute values
        let mut gt_pos = None;
        let mut quote: Option<u8> = None;
        for (idx, b) in rest.bytes().enumerate().skip(1) {
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
            } else if b == b'"' || b == b'\'' {
                quote = Some(b);
            } else if b == b'>' {
                gt_pos = Some(idx);
                break;
            }
        }
        let Some(gt) = gt_pos else {
            return Err("WebDAV XML 标签未闭合".into());
        };
        let inner = rest[1..gt].trim();
        cursor = tag_start + gt + 1;

        if let Some(close_raw) = inner.strip_prefix('/') {
            let close_name = close_raw.trim();
            let Some(popped) = stack.pop() else {
                return Err("WebDAV XML 闭合标签不匹配".into());
            };
            if popped.raw_qname != close_name {
                return Err("WebDAV XML 闭合标签与开始标签不匹配".into());
            }
            if stack.is_empty() {
                root_closed = true;
            }
            if is_dav(&popped, "propstat") && in_propstat {
                if cur_propstat_has_collection && status_is_200(&cur_propstat_status) {
                    cur_resp_is_collection = true;
                }
                in_propstat = false;
                cur_propstat_status.clear();
                cur_propstat_has_collection = false;
            } else if is_dav(&popped, "response") && in_response {
                parsed_responses.push(ParsedResp {
                    href: std::mem::take(&mut cur_href),
                    is_collection: cur_resp_is_collection,
                });
                in_response = false;
                cur_resp_is_collection = false;
            }
            continue;
        }

        let self_closing = inner.ends_with('/');
        let tag_body = inner.trim_end_matches('/').trim();
        let (raw_name, attr_str) = match tag_body.find(|c: char| c.is_ascii_whitespace()) {
            Some(pos) => (&tag_body[..pos], &tag_body[pos..]),
            None => (tag_body, ""),
        };
        if raw_name.is_empty() {
            return Err("WebDAV XML 包含空标签".into());
        }
        let mut ns_map = stack
            .last()
            .map(|f| f.ns_map.clone())
            .unwrap_or_default();
        if !attr_str.is_empty() {
            parse_xmlns_attrs(attr_str, &mut ns_map);
        }
        let (ns, local) = resolve_qname(raw_name, &ns_map);
        let frame = XmlFrame {
            raw_qname: raw_name.to_owned(),
            ns,
            local,
            ns_map,
        };

        if root_closed {
            return Err("WebDAV XML 包含多个根元素".into());
        }
        if !saw_root {
            saw_root = true;
            root_is_multistatus = is_dav(&frame, "multistatus");
            if !root_is_multistatus {
                return Err("服务器未返回有效的 WebDAV Multi-Status 响应".into());
            }
            if self_closing {
                root_closed = true;
            }
        }

        let entering_response =
            stack.len() == 1 && is_dav(&frame, "response") && root_is_multistatus;
        let entering_propstat = in_response && stack.len() == 2 && is_dav(&frame, "propstat");
        let is_collection_elem = in_propstat
            && is_dav(&frame, "collection")
            && stack.last().is_some_and(|p| is_dav(p, "resourcetype"))
            && stack
                .len()
                .checked_sub(2)
                .and_then(|i| stack.get(i))
                .is_some_and(|p| is_dav(p, "prop"));

        if is_collection_elem {
            cur_propstat_has_collection = true;
        }

        if !self_closing {
            if stack.len() >= 64 {
                return Err("WebDAV XML 嵌套层级过深".into());
            }
            if entering_response {
                in_response = true;
                cur_href.clear();
                cur_resp_is_collection = false;
            } else if entering_propstat {
                in_propstat = true;
                cur_propstat_status.clear();
                cur_propstat_has_collection = false;
            }
            stack.push(frame);
        }
    }

    if !saw_root || !root_is_multistatus || !stack.is_empty() {
        return Err("服务器返回的 WebDAV XML 不完整或格式无效".into());
    }

    let mut seen = std::collections::HashSet::new();
    let mut folders = Vec::new();
    let mut truncated = false;

    for resp in parsed_responses {
        if !resp.is_collection || resp.href.trim().is_empty() {
            continue;
        }
        let href = resp.href.trim();
        let raw_path = if href.starts_with("http://") || href.starts_with("https://") {
            match url::Url::parse(href) {
                Ok(u) => u.path().to_owned(),
                Err(_) => continue,
            }
        } else {
            href.split(['?', '#']).next().unwrap_or("").to_owned()
        };
        let mut segs = Vec::new();
        let mut bad = false;
        for part in raw_path.split('/').filter(|p| !p.is_empty()) {
            match percent_encoding::percent_decode_str(part).decode_utf8() {
                Ok(s) => {
                    let owned = s.into_owned();
                    // Validate each decoded segment individually before joining so an encoded
                    // separator (%2F / %5C) cannot forge extra path levels (R2-M06).
                    if validate_segment(&owned).is_err() {
                        bad = true;
                        break;
                    }
                    segs.push(owned);
                }
                Err(_) => {
                    bad = true;
                    break;
                }
            }
        }
        if bad || segs.len() < base_parts.len() {
            continue;
        }
        if !segs.starts_with(&base_parts) {
            continue;
        }
        let rel = &segs[base_parts.len()..];
        // Strictly enforce Depth: 1 direct child directory (M-04)
        if rel.len() != browse_parts.len() + 1 {
            continue;
        }
        if !rel.starts_with(&browse_parts) {
            continue;
        }
        let rel_path = format!("/{}", rel.join("/"));
        let Ok(clean_path) = normalize_mount_path(&rel_path) else {
            continue;
        };
        if !seen.insert(clean_path.clone()) {
            continue;
        }
        if folders.len() >= 500 {
            truncated = true;
            break;
        }
        let name = rel.last().cloned().unwrap_or_else(|| clean_path.clone());
        folders.push(FolderItem {
            name,
            path: clean_path,
        });
    }
    folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok((folders, truncated))
}

pub fn browse_folders(
    base_url: &str,
    browse_path: &str,
    username: &str,
    password: &str,
    using_saved_cred: bool,
    allow_insecure_http: bool,
) -> Res<BrowseResult> {
    let norm_base = normalize_base_url(base_url)?;
    let norm_path = normalize_mount_path(browse_path)?;
    let full_url = join_webdav_url(&norm_base, &norm_path)?;
    let u = url::Url::parse(&full_url).map_err(|_| "地址错误")?;

    let has_creds = !username.trim().is_empty() && !password.is_empty();
    if u.scheme() == "http" && has_creds && using_saved_cred && !allow_insecure_http {
        return Err(
            "当前为 HTTP 明文地址，默认不自动发送已保存密码浏览目录；如确认处于可信内网，请勾选「允许 HTTP 凭据浏览」后重试"
                .into(),
        );
    }

    let mut req_path = if u.path().is_empty() {
        "/".to_owned()
    } else {
        u.path().to_owned()
    };
    if !req_path.ends_with('/') {
        req_path.push('/');
    }
    let body = br#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:displayname/></d:prop></d:propfind>"#;
    let auth_header = if has_creds {
        let pair = Zeroizing::new(format!("{}:{password}", username.trim()));
        let encoded = base64_encode(pair.as_bytes());
        Some(Zeroizing::new(format!("Authorization: Basic {}\r\n", *encoded)))
    } else {
        None
    };

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    let apply_remaining_timeout = |handle: *mut c_void| -> Res<()> {
        let rem = deadline.saturating_duration_since(std::time::Instant::now());
        if rem.is_zero() {
            return Err("目录浏览超时，请检查网络连接或手动输入目录路径".into());
        }
        let ms = rem.as_millis().clamp(1, 5000) as i32;
        let conn_ms = ms.min(3500);
        unsafe { check(WinHttpSetTimeouts(handle, conn_ms, conn_ms, ms, ms)) }
    };

    unsafe {
        let session = Http::new(WinHttpOpen(
            wide("WebDAVDrive/3").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        apply_remaining_timeout(session.0)?;
        let host = Http::new(WinHttpConnect(
            session.0,
            wide(u.host_str().unwrap()).as_ptr(),
            u.port_or_known_default().unwrap(),
            0,
        ))?;
        let req = Http::new(WinHttpOpenRequest(
            host.0,
            wide("PROPFIND").as_ptr(),
            wide(&req_path).as_ptr(),
            null(),
            null(),
            null(),
            if u.scheme() == "https" {
                WINHTTP_FLAG_SECURE
            } else {
                0
            },
        ))?;
        // Always disable redirects so credentials never leak across hosts, and disable
        // automatic OS default logon (HIGH policy) while permitting explicit WinHttpSetCredentials.
        let disable_flags: u32 = WINHTTP_DISABLE_REDIRECTS;
        check(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&disable_flags as *const u32).cast(),
            4,
        ))?;
        let autologon: u32 = WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH;
        check(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_AUTOLOGON_POLICY,
            (&autologon as *const u32).cast(),
            4,
        ))?;

        let query_status = |h: *mut c_void| -> Res<u32> {
            let mut code = 0u32;
            let mut size = 4;
            check(WinHttpQueryHeaders(
                h,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut code as *mut u32).cast(),
                &mut size,
                null_mut(),
            ))?;
            Ok(code)
        };

        // Initial PROPFIND Depth: 1 request (with Basic auth if creds provided)
        let mut init_headers = Zeroizing::new(
            "Depth: 1\r\nContent-Type: application/xml; charset=utf-8\r\n".to_owned(),
        );
        if let Some(auth) = &auth_header {
            init_headers.push_str(auth);
        }
        let init_headers_w = Zeroizing::new(wide(&init_headers));
        apply_remaining_timeout(req.0)?;
        check(WinHttpSendRequest(
            req.0,
            init_headers_w.as_ptr(),
            u32::MAX,
            body.as_ptr().cast(),
            body.len() as u32,
            body.len() as u32,
            0,
        ))?;
        apply_remaining_timeout(req.0)?;
        check(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut code = query_status(req.0)?;

        // Official WinHTTP challenge-response retry on the SAME request handle (M-02)
        if code == 401 && has_creds {
            apply_remaining_timeout(req.0)?;
            // Drain tiny 401 body so handle is clean for resend
            let mut drain = [0u8; 4096];
            let mut drained = 0usize;
            while drained < 65536 {
                apply_remaining_timeout(req.0)?;
                let mut read = 0u32;
                if WinHttpReadData(req.0, drain.as_mut_ptr().cast(), drain.len() as u32, &mut read)
                    == 0
                    || read == 0
                {
                    break;
                }
                drained += read as usize;
            }
            let mut supported = 0u32;
            let mut first_scheme = 0u32;
            let mut auth_target = 0u32;
            if WinHttpQueryAuthSchemes(req.0, &mut supported, &mut first_scheme, &mut auth_target)
                != 0
                && (supported & WINHTTP_AUTH_SCHEME_DIGEST) != 0
            {
                let u_w = wide(username.trim());
                let p_w = Zeroizing::new(wide(password));
                check(WinHttpSetCredentials(
                    req.0,
                    auth_target,
                    WINHTTP_AUTH_SCHEME_DIGEST,
                    u_w.as_ptr(),
                    p_w.as_ptr(),
                    null_mut(),
                ))?;
                // Strip our manual Authorization: Basic header before WinHTTP attaches Digest
                let strip = wide("Authorization:\r\n");
                let _ = WinHttpAddRequestHeaders(
                    req.0,
                    strip.as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_REPLACE,
                );
                let resend_headers =
                    wide("Depth: 1\r\nContent-Type: application/xml; charset=utf-8\r\n");
                apply_remaining_timeout(req.0)?;
                check(WinHttpSendRequest(
                    req.0,
                    resend_headers.as_ptr(),
                    u32::MAX,
                    body.as_ptr().cast(),
                    body.len() as u32,
                    body.len() as u32,
                    0,
                ))?;
                apply_remaining_timeout(req.0)?;
                check(WinHttpReceiveResponse(req.0, null_mut()))?;
                code = query_status(req.0)?;
            }
        }

        match code {
            207 | 200 => {
                const MAX_XML_BYTES: usize = 2 * 1024 * 1024;
                let mut data = Vec::new();
                let mut chunk = [0u8; 8192];
                loop {
                    apply_remaining_timeout(req.0)?;
                    let mut read = 0u32;
                    check(WinHttpReadData(
                        req.0,
                        chunk.as_mut_ptr().cast(),
                        chunk.len() as u32,
                        &mut read,
                    ))?;
                    if read == 0 {
                        break;
                    }
                    if data.len().saturating_add(read as usize) > MAX_XML_BYTES {
                        return Err("目录列表响应过大，请手动输入子目录路径".into());
                    }
                    data.extend_from_slice(&chunk[..read as usize]);
                }
                apply_remaining_timeout(req.0)?;
                let xml = String::from_utf8_lossy(&data);
                let (folders, truncated) = parse_propfind_folders(&xml, &norm_base, &norm_path)?;
                Ok(BrowseResult {
                    path: norm_path,
                    folders,
                    truncated,
                })
            }
            401 => Err(if !has_creds {
                "服务器需要登录，请先填写用户名和密码后再浏览目录".into()
            } else {
                "账号或密码错误，服务器拒绝访问（HTTP 401）".into()
            }),
            403 => Err("当前账号无权浏览该目录（HTTP 403）".into()),
            404 => Err("目标目录不存在（HTTP 404）".into()),
            405 => Err("该地址不支持 WebDAV 目录枚举（HTTP 405）".into()),
            301 | 302 | 307 | 308 => Err(format!(
                "地址发生重定向（HTTP {code}），请检查 HTTPS 或目录前缀"
            )),
            _ => Err(format!("浏览目录失败（HTTP {code}）")),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webdav_paths_preserve_case_and_reject_other_parents() {
        let mut xml = String::from(r#"<D:multistatus xmlns:D="DAV:">"#);
        for path in ["dav/A/Design", "dav/A/design", "dav/A/Design", "DAV/A/x", "dav/a/y"] {
            xml.push_str(&format!(
                "<D:response><D:href>/{path}/</D:href><D:propstat><D:prop>\
                 <D:resourcetype><D:collection/></D:resourcetype></D:prop>\
                 <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"
            ));
        }
        xml.push_str("</D:multistatus>");
        let (folders, _) = parse_propfind_folders(&xml, "https://host/dav", "/A").unwrap();
        let paths: Vec<_> = folders.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/A/Design", "/A/design"]);
        let target = r"\\host@SSL\DavWWWRoot\dav\Design";
        assert!(same_target(r"\\HOST@ssl\DavWWWRoot\dav\Design\", target));
        assert!(!same_target(r"\\HOST@ssl\DavWWWRoot\dav\design", target));
    }

    #[test]
    fn local_probe_uses_shared_directory() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}/team", listener.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let headers = BufReader::new(&stream)
                .lines()
                .map_while(Result::ok)
                .take_while(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            stream
                .write_all(
                    b"HTTP/1.1 207 Multi-Status\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
            headers
        });
        let reply = probe_url(&addr).unwrap();
        let headers = t.join().unwrap();
        assert!(reply.contains("207"));
        assert!(headers.starts_with("propfind /team "));
        assert!(headers.contains("depth: 0"));
        assert!(!headers.contains("authorization:"));
    }
    #[test]
    fn local_browse_parses_multistatus_folders() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/dav", listener.local_addr().unwrap());
        let xml = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<D:multistatus xmlns:D="DAV:" xmlns:x="http://other.example">"#,
            r#"<!-- comment -->"#,
            r#"<D:response><D:href>/dav/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/%E8%AE%BE%E8%AE%A1%E8%B5%84%E6%96%99/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/%E9%A2%84%E7%AE%97%2520%E5%BD%92%E6%A1%A3/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/grand/child/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/foreign_ns/</D:href><D:propstat><D:prop><D:resourcetype><x:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/not_found_prop/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat></D:response>"#,
            r#"<D:response><D:href>/dav/readme.txt</D:href><D:propstat><D:prop><D:resourcetype/></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#,
            r#"</D:multistatus>"#
        );
        let xml_owned = xml.to_owned();
        let t = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let headers = BufReader::new(&stream)
                .lines()
                .map_while(Result::ok)
                .take_while(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            let resp = format!(
                "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                xml_owned.len(),
                xml_owned
            );
            stream.write_all(resp.as_bytes()).unwrap();
            headers
        });
        // Saved credentials over HTTP without opt-in must be rejected (M-03).
        assert!(browse_folders(&base, "/", "alice", "secret", true, false).is_err());
        let res = browse_folders(&base, "/", "alice", "secret", true, true).unwrap();
        let headers = t.join().unwrap();
        assert!(headers.contains("depth: 1"));
        assert!(headers.contains("authorization: basic "));
        assert_eq!(res.path, "/");
        assert!(!res.truncated);
        // Only direct children with 200-OK DAV:collection are returned; literal %20 preserved!
        assert_eq!(res.folders.len(), 2);
        assert_eq!(res.folders[0].path, "/设计资料");
        assert_eq!(res.folders[1].path, "/预算%20归档");
        // Plain HTML 200, malformed XML, mismatched prefix close, or multiple roots must return Err (R2-M06).
        assert!(parse_propfind_folders("<html><body>hi</body></html>", &base, "/").is_err());
        assert!(parse_propfind_folders("<D:multistatus xmlns:D=\"DAV:\"><D:response>", &base, "/").is_err());
        assert!(parse_propfind_folders("<D:multistatus xmlns:D=\"DAV:\" xmlns:d=\"DAV:\"></d:multistatus>", &base, "/").is_err());
        assert!(parse_propfind_folders("<D:multistatus xmlns:D=\"DAV:\"/><D:multistatus xmlns:D=\"DAV:\"/>", &base, "/").is_err());
        // Decoded segment containing %2F slash must be rejected rather than splitting levels (R2-M06).
        let slash_xml = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/a%2Fb/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"#;
        assert!(parse_propfind_folders(slash_xml, &base, "/").unwrap().0.is_empty());
    }
    #[test]
    fn local_browse_digest_challenge_same_handle() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/dav", listener.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let read_req = |r: &mut BufReader<std::net::TcpStream>| -> String {
                let mut hdrs = Vec::new();
                let mut content_len = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    let trimmed = line.trim_end_matches(['\r', '\n']);
                    if trimmed.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = trimmed.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                    hdrs.push(trimmed.to_lowercase());
                }
                if content_len > 0 {
                    let mut body = vec![0u8; content_len];
                    let _ = r.read_exact(&mut body);
                }
                hdrs.join("\n")
            };
            let first = read_req(&mut reader);
            stream
                .write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"dav\", nonce=\"abc123\", qop=\"auth\"\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n",
                )
                .unwrap();
            let second = read_req(&mut reader);
            let xml = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/docs/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
            let resp = format!(
                "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                xml.len(),
                xml
            );
            stream.write_all(resp.as_bytes()).unwrap();
            (first, second)
        });
        let res = browse_folders(&base, "/", "alice", "secret", false, false).unwrap();
        let (first, second) = t.join().unwrap();
        assert!(first.contains("authorization: basic "));
        assert!(second.contains("authorization: digest "));
        assert!(!second.contains("authorization: basic "));
        assert_eq!(res.folders.len(), 1);
        assert_eq!(res.folders[0].path, "/docs");
    }
    #[test]
    fn service_and_cleanup_policy() {
        assert_eq!(start_result(ERROR_ACCESS_DENIED), Ok(true));
        assert!(start_result(ERROR_SERVICE_DISABLED).is_err());
        assert_eq!(start_result(ERROR_SERVICE_ALREADY_RUNNING), Ok(false));
        assert!(start_result_explicit(ERROR_ACCESS_DENIED).is_err());
        assert!(start_result_explicit(ERROR_SERVICE_DISABLED).is_err());
        assert!(start_result_explicit(ERROR_SERVICE_ALREADY_RUNNING).is_ok());
        assert_eq!(
            cancel_flags("stale", true),
            Ok(Some(CONNECT_UPDATE_PROFILE))
        );
        assert!(cancel_flags("online", true).is_err());
        assert!(cancel_flags("occupied", true).is_err());
        assert!(cancel_flags("stale", false).is_err());
        assert_eq!(cancel_flags("online", false), Ok(Some(0)));
    }
    #[test]
    fn startup_command_parsing_is_exact() {
        let (exe, args) = parse_startup_command(r#""C:\my--tray-app\webdav-agent.exe" --autostart"#);
        assert_eq!(exe, r"C:\my--tray-app\webdav-agent.exe");
        assert!(!args.iter().any(|a| a.eq_ignore_ascii_case("--tray")));
        assert!(args.iter().any(|a| a.eq_ignore_ascii_case("--autostart")));
        let (exe2, args2) = parse_startup_command(r#""C:\Apps\webdav-agent.exe" --tray"#);
        assert_eq!(exe2, r"C:\Apps\webdav-agent.exe");
        assert!(args2.iter().any(|a| a.eq_ignore_ascii_case("--tray")));
    }
    #[test]
    fn cache_cleanup_only_touches_known_cache_subdirs() {
        let root = std::env::temp_dir().join(format!(
            "dav-cache-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let cache = root.join("Default").join("Cache");
        let prefs = root.join("Default").join("Preferences");
        let storage = root.join("Default").join("Local Storage").join("user.db");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(storage.parent().unwrap()).unwrap();
        fs::write(cache.join("blob.bin"), vec![1u8; 4096]).unwrap();
        fs::write(&prefs, b"keep-me").unwrap();
        fs::write(&storage, b"important-data").unwrap();
        // Size only counts explicit cache subdirs, not Preferences or Local Storage.
        assert_eq!(cache_size_in(&root).unwrap().bytes, 4096);
        let msg = clear_cache_targets_in(&root).unwrap();
        assert!(msg.contains("已清理"));
        assert_eq!(cache_size_in(&root).unwrap().bytes, 0);
        // Non-cache user profile data must remain completely intact!
        assert_eq!(fs::read(&prefs).unwrap(), b"keep-me");
        assert_eq!(fs::read(&storage).unwrap(), b"important-data");
        // Missing intermediate dir must return Ok(None), never a partial parent path (R-01).
        let empty_root = root.join("empty-root");
        fs::create_dir_all(&empty_root).unwrap();
        assert_eq!(
            resolve_safe_existing_dir(&empty_root, &["Default", "Cache"]).unwrap(),
            None
        );
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn actual_system_drive_is_protected() {
        let mut p = demo_mount();
        p.drive = std::env::var("SystemDrive").unwrap()[..1].into();
        assert_eq!(state(&p).unwrap(), "occupied");
    }
}
