use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use url::Url;

pub type Res<T> = Result<T, String>;

const PATH_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}');

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
}

impl Language {
    pub fn from_lang_id(id: u16) -> Self {
        // PRIMARYLANGID covers all Chinese Windows display language variants.
        if id & 0x03ff == 0x04 {
            Self::Chinese
        } else {
            Self::English
        }
    }

    pub fn system() -> Self {
        Self::from_lang_id(unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultUILanguage()
        })
    }

    pub fn text(self, english: &'static str, chinese: &'static str) -> &'static str {
        match self {
            Self::System => Self::system().text(english, chinese),
            Self::Chinese => chinese,
            Self::English => english,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    // None allows the first UI launch to import a pre-existing WebView preference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    pub autostart: bool,
    pub start_minimized: bool,
    pub auto_reconnect: bool,
    pub check_interval_secs: u64,
    pub retry_base_secs: u64,
    pub max_retries: usize,
    pub log_limit: usize,
}
impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: None,
            autostart: false,
            start_minimized: true,
            auto_reconnect: true,
            check_interval_secs: 60,
            retry_base_secs: 5,
            max_retries: 5,
            log_limit: 120,
        }
    }
}
impl AppSettings {
    pub fn validate(&self) -> Res<()> {
        if !(15..=3600).contains(&self.check_interval_secs) {
            return Err("状态检查间隔需在 15 至 3600 秒之间".into());
        }
        if !(3..=120).contains(&self.retry_base_secs) {
            return Err("重连基础间隔需在 3 至 120 秒之间".into());
        }
        if self.max_retries > 10 {
            return Err("最大重试次数不能超过 10 次".into());
        }
        if !(50..=1000).contains(&self.log_limit) {
            return Err("日志保留条数需在 50 至 1000 条之间".into());
        }
        Ok(())
    }
    pub fn retry_delay_secs(&self, attempt: usize) -> Option<u64> {
        if attempt >= self.max_retries {
            return None;
        }
        let factor = 3u64.saturating_pow(attempt as u32);
        Some(self.retry_base_secs.saturating_mul(factor).min(600))
    }
}

/// Legacy v3.0/v3.1 flat profile format (`profiles.json`) preserved for automatic migration.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyProfile {
    pub name: String,
    pub address: String,
    pub username: String,
    pub drive: String,
    #[serde(default)]
    pub revision: u64,
    pub remember: bool,
    pub auto: bool,
}
impl LegacyProfile {
    pub fn legacy_key(&self) -> String {
        format!("WebDAVDrive3/{}/{}", self.drive, self.revision)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Mount {
    pub name: String,
    pub path: String,
    pub drive: String,
    pub auto: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub username: String,
    #[serde(default)]
    pub revision: u64,
    pub remember: bool,
    pub mounts: Vec<Mount>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerStore {
    pub version: u32,
    pub servers: Vec<Server>,
}

/// Flattened mount target used by WNet / WinHTTP / auto-reconnect runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedMount {
    pub server_id: String,
    pub server_name: String,
    pub name: String,
    pub path: String,
    pub address: String,
    pub username: String,
    pub drive: String,
    pub cred_key: String,
    pub remember: bool,
    pub auto: bool,
}

pub fn validate_segment(name: &str) -> Res<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || name.chars().any(char::is_control)
        || name.ends_with(['.', ' '])
    {
        return Err("共享目录包含无效字符或非法路径".into());
    }
    Ok(())
}

pub fn parse_and_validate_url(raw: &str) -> Res<(Url, Vec<String>)> {
    let u = Url::parse(raw.trim()).map_err(|_| "请输入完整的 WebDAV 地址")?;
    if !matches!(u.scheme(), "https" | "http")
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.port() == Some(0)
    {
        return Err("仅支持不含账号、参数及片段的 HTTP(S) 地址".into());
    }
    let host = u.host_str().ok_or("缺少服务器地址")?;
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        return Err("请使用域名或 IPv4 地址".into());
    }
    let mut parts = Vec::new();
    for part in u.path().split('/').filter(|p| !p.is_empty()) {
        let decoded = percent_decode_str(part)
            .decode_utf8()
            .map_err(|_| "路径编码无效")?
            .into_owned();
        validate_segment(&decoded)?;
        parts.push(decoded);
    }
    Ok((u, parts))
}

pub fn normalize_base_url(raw: &str) -> Res<String> {
    let (u, parts) = parse_and_validate_url(raw)?;
    let host = u.host_str().ok_or("缺少服务器地址")?;
    let mut out = format!("{}://{}", u.scheme(), host);
    if let Some(port) = u.port() {
        out.push_str(&format!(":{port}"));
    }
    for seg in parts {
        out.push('/');
        out.push_str(&utf8_percent_encode(&seg, PATH_ENCODE_SET).to_string());
    }
    Ok(out)
}

/// Normalizes an already-decoded directory path (never percent-decodes!).
/// URL / href percent-decoding must occur exactly once at the network/URL boundary (H-03).
pub fn normalize_mount_path(raw: &str) -> Res<String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "/" {
        return Ok("/".into());
    }
    let mut clean = Vec::new();
    for seg in trimmed.split('/').filter(|p| !p.is_empty()) {
        validate_segment(seg)?;
        clean.push(seg);
    }
    if clean.is_empty() {
        Ok("/".into())
    } else {
        Ok(format!("/{}", clean.join("/")))
    }
}

pub fn join_webdav_url(base_url: &str, mount_path: &str) -> Res<String> {
    let base = normalize_base_url(base_url)?;
    let path = normalize_mount_path(mount_path)?;
    if path == "/" {
        return Ok(base);
    }
    let mut out = base;
    for seg in path.split('/').filter(|p| !p.is_empty()) {
        out.push('/');
        out.push_str(&utf8_percent_encode(seg, PATH_ENCODE_SET).to_string());
    }
    Ok(out)
}

pub fn url_to_unc(full_url: &str) -> Res<String> {
    let (u, parts) = parse_and_validate_url(full_url)?;
    let host = u.host_str().ok_or("缺少服务器地址")?;
    let mut path = format!(
        r"\\{host}{}",
        if u.scheme() == "https" { "@SSL" } else { "" }
    );
    if let Some(port) = u.port() {
        path.push_str(&format!("@{port}"));
    }
    path.push_str(r"\DavWWWRoot");
    for seg in parts {
        path.push('\\');
        path.push_str(&seg);
    }
    Ok(path)
}

pub fn url_endpoint(full_url: &str) -> Option<String> {
    url_to_unc(full_url)
        .ok()?
        .split('\\')
        .nth(2)
        .map(str::to_owned)
}

impl Mount {
    pub fn validate(&self, server_remember: bool) -> Res<()> {
        if self.drive.len() != 1 || !self.drive.as_bytes()[0].is_ascii_uppercase() {
            return Err("盘符无效".into());
        }
        if self.name.trim().is_empty()
            || self.name.chars().any(char::is_control)
            || self.path.chars().any(char::is_control)
        {
            return Err("请填写有效的目录名称与路径".into());
        }
        normalize_mount_path(&self.path)?;
        if self.auto && !server_remember {
            return Err("自动连接需要先开启「记住密码」".into());
        }
        Ok(())
    }
}

impl Server {
    pub fn endpoint(&self) -> Option<String> {
        url_endpoint(&self.base_url)
    }
    pub fn cred_key(&self) -> String {
        format!("WebDAVDrive3/server/{}/{}", self.id, self.revision)
    }
    pub fn same_login(&self, other: &Self) -> bool {
        self.id == other.id
            && self.base_url == other.base_url
            && self.username == other.username
    }
    pub fn normalize(&mut self) -> Res<()> {
        self.id = self.id.trim().to_owned();
        self.name = self.name.trim().to_owned();
        self.username = self.username.trim().to_owned();
        self.base_url = normalize_base_url(&self.base_url)?;
        for m in &mut self.mounts {
            m.name = m.name.trim().to_owned();
            m.drive = m.drive.trim().to_ascii_uppercase();
            m.path = normalize_mount_path(&m.path)?;
        }
        Ok(())
    }
    pub fn validate(&self) -> Res<()> {
        if self.id.is_empty()
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return Err("服务器标识无效".into());
        }
        if self.name.trim().is_empty()
            || self.username.trim().is_empty()
            || [&self.name, &self.username, &self.base_url]
                .iter()
                .any(|v| v.chars().any(char::is_control))
        {
            return Err("请填写服务器名称、地址和用户名".into());
        }
        normalize_base_url(&self.base_url)?;
        if self.mounts.is_empty() {
            return Err("请至少添加一个目录盘符映射".into());
        }
        for m in &self.mounts {
            m.validate(self.remember)?;
            let full = join_webdav_url(&self.base_url, &m.path)?;
            url_to_unc(&full)?;
        }
        Ok(())
    }
    pub fn resolve(&self, m: &Mount) -> Res<ResolvedMount> {
        let address = join_webdav_url(&self.base_url, &m.path)?;
        Ok(ResolvedMount {
            server_id: self.id.clone(),
            server_name: self.name.clone(),
            name: m.name.clone(),
            path: normalize_mount_path(&m.path)?,
            address,
            username: self.username.clone(),
            drive: m.drive.clone(),
            cred_key: self.cred_key(),
            remember: self.remember,
            auto: m.auto,
        })
    }
    pub fn resolved_mounts(&self) -> Vec<ResolvedMount> {
        self.mounts
            .iter()
            .filter_map(|m| self.resolve(m).ok())
            .collect()
    }
}

impl ResolvedMount {
    pub fn target(&self) -> Res<String> {
        url_to_unc(&self.address)
    }
    pub fn endpoint(&self) -> Option<String> {
        url_endpoint(&self.address)
    }
    pub fn key(&self) -> &str {
        &self.cred_key
    }
}

pub fn validate_servers(servers: &[Server]) -> Res<()> {
    let mut seen_ids = HashSet::new();
    let mut seen_names = HashSet::new();
    let mut seen_drives: HashMap<String, String> = HashMap::new();
    let mut endpoint_users: HashMap<String, String> = HashMap::new();

    for s in servers {
        s.validate()?;
        if !seen_ids.insert(s.id.clone()) {
            return Err("服务器标识重复".into());
        }
        if !seen_names.insert(s.name.to_lowercase()) {
            return Err(format!("服务器名称「{}」已使用", s.name));
        }
        if let Some(ep) = s.endpoint() {
            let ep_key = ep.to_lowercase();
            if let Some(prev_user) = endpoint_users.get(&ep_key) {
                if !prev_user.eq_ignore_ascii_case(&s.username) {
                    return Err("同一服务器端点请使用相同账号".into());
                }
            } else {
                endpoint_users.insert(ep_key, s.username.clone());
            }
        }
        for m in &s.mounts {
            if let Some(owner_name) = seen_drives.get(&m.drive) {
                return Err(format!("{}: 已分配给「{}」", m.drive, owner_name));
            }
            seen_drives.insert(m.drive.clone(), format!("{} · {}", s.name, m.name));
            let full = join_webdav_url(&s.base_url, &m.path)?;
            url_to_unc(&full)?;
        }
    }
    Ok(())
}

/// Groups legacy v3.0/v3.1 flat profiles sharing the same origin + username into v3.2 Servers.
/// Returns `(servers, legacy_keys_per_server)` for credential migration.
pub fn migrate_legacy_profiles(
    profiles: &[LegacyProfile],
    base_rev: u64,
) -> Res<(Vec<Server>, Vec<(String, Vec<String>)>)> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, (String, String, String, Vec<&LegacyProfile>)> = HashMap::new();

    for p in profiles {
        let (u, _) = parse_and_validate_url(&p.address)?;
        let host = u.host_str().ok_or("缺少服务器地址")?;
        let mut origin = format!("{}://{}", u.scheme(), host);
        if let Some(port) = u.port() {
            origin.push_str(&format!(":{port}"));
        }
        let key = format!("{}|{}", origin.to_lowercase(), p.username.to_lowercase());
        if !groups.contains_key(&key) {
            order.push(key.clone());
            groups.insert(
                key.clone(),
                (origin, host.to_owned(), p.username.trim().to_owned(), Vec::new()),
            );
        }
        groups.get_mut(&key).unwrap().3.push(p);
    }

    let mut used_names = HashSet::new();
    let mut servers = Vec::new();
    let mut cred_sources = Vec::new();

    for (idx, key) in order.into_iter().enumerate() {
        let (origin, host, username, list) = groups.remove(&key).unwrap();
        let id = format!("srv-{}", idx + 1);
        let base_name = if list.len() == 1 {
            let trimmed = list[0].name.trim();
            if trimmed.is_empty() {
                host.clone()
            } else {
                trimmed.to_owned()
            }
        } else {
            host.clone()
        };
        let mut name = base_name.clone();
        let mut suffix = 2usize;
        while !used_names.insert(name.to_lowercase()) {
            name = format!("{base_name} ({suffix})");
            suffix += 1;
        }
        let remember = list.iter().any(|p| p.remember);
        let revision = if remember {
            base_rev.saturating_add(idx as u64 + 1)
        } else {
            0
        };
        let mut legacy_keys = Vec::new();
        let mut mounts = Vec::new();
        for p in list {
            let (_, parts) = parse_and_validate_url(&p.address)?;
            let path = if parts.is_empty() {
                "/".into()
            } else {
                format!("/{}", parts.join("/"))
            };
            if p.remember {
                legacy_keys.push(p.legacy_key());
            }
            mounts.push(Mount {
                name: p.name.trim().to_owned(),
                path,
                drive: p.drive.trim().to_ascii_uppercase(),
                auto: p.auto && remember,
            });
        }
        cred_sources.push((id.clone(), legacy_keys));
        servers.push(Server {
            id,
            name,
            base_url: origin,
            username,
            revision,
            remember,
            mounts,
        });
    }
    validate_servers(&servers)?;
    Ok((servers, cred_sources))
}

#[cfg(test)]
pub fn demo_server() -> Server {
    Server {
        id: "srv-1".into(),
        name: "团队文件库".into(),
        base_url: "https://files.example.com:8443".into(),
        username: "user".into(),
        revision: 1,
        remember: true,
        mounts: vec![
            Mount {
                name: "资料".into(),
                path: "/a b/设计".into(),
                drive: "Z".into(),
                auto: true,
            },
            Mount {
                name: "团队".into(),
                path: "/team".into(),
                drive: "Y".into(),
                auto: false,
            },
        ],
    }
}

#[cfg(test)]
pub fn demo_mount() -> ResolvedMount {
    let s = demo_server();
    s.resolve(&s.mounts[0]).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_and_base_prefix() {
        let m = demo_mount();
        assert_eq!(
            m.target().unwrap(),
            r"\\files.example.com@SSL@8443\DavWWWRoot\a b\设计"
        );
        let u1 = join_webdav_url("http://host:80/", "/").unwrap();
        assert_eq!(url_to_unc(&u1).unwrap(), r"\\host\DavWWWRoot");
        let u2 = join_webdav_url("https://host:443/dav/", "/docs/设计").unwrap();
        assert_eq!(
            url_to_unc(&u2).unwrap(),
            r"\\host@SSL\DavWWWRoot\dav\docs\设计"
        );
    }
    #[test]
    fn rejects_invalid_urls_and_paths() {
        for a in [
            "file:///disk",
            "https://u:p@server/",
            "https://host/a%5Cb",
            "https://host/%00",
            "https://host/?k=1",
        ] {
            let mut s = demo_server();
            s.base_url = a.into();
            assert!(s.validate().is_err());
        }
        for p in ["/../secret", "/a:b", "/dir.", "/bad*name"] {
            let mut s = demo_server();
            s.mounts[0].path = p.into();
            assert!(s.validate().is_err());
        }
    }
    #[test]
    fn server_and_mount_conflicts() {
        let s1 = demo_server();
        assert!(validate_servers(&[s1.clone()]).is_ok());

        // Duplicate drive across servers
        let mut s2 = demo_server();
        s2.id = "srv-2".into();
        s2.name = "备份文件库".into();
        s2.base_url = "https://backup.example.com:8443".into();
        assert!(validate_servers(&[s1.clone(), s2.clone()]).is_err());

        // Distinct drives on different servers succeeds
        s2.mounts = vec![Mount {
            name: "归档".into(),
            path: "/archive".into(),
            drive: "X".into(),
            auto: false,
        }];
        assert!(validate_servers(&[s1.clone(), s2.clone()]).is_ok());

        // Same endpoint with different username must fail
        s2.base_url = s1.base_url.clone();
        s2.username = "other".into();
        assert!(validate_servers(&[s1.clone(), s2]).is_err());

        // Same directory mapped to two different drives is allowed (3.1.0 compatibility, H-02)
        let mut same_dir = s1;
        same_dir.mounts[1].path = "/a b/设计".into();
        assert!(validate_servers(&[same_dir]).is_ok());
    }
    #[test]
    fn literal_percent_path_roundtrip_is_idempotent() {
        // Folder literally named "预算%20归档" or "100%25#a" must never be double-decoded (H-03).
        let raw = "/预算%20归档/100%25#a";
        let n1 = normalize_mount_path(raw).unwrap();
        let n2 = normalize_mount_path(&n1).unwrap();
        assert_eq!(n1, raw);
        assert_eq!(n2, raw);
        let url = join_webdav_url("https://files.example.com:8443", &n1).unwrap();
        assert!(url.contains("%2520"));
        assert!(url.contains("%2525"));
        assert!(url.contains("%23"));
        assert_eq!(
            url_to_unc(&url).unwrap(),
            r"\\files.example.com@SSL@8443\DavWWWRoot\预算%20归档\100%25#a"
        );
    }
    #[test]
    fn migrates_legacy_same_target_multi_drive() {
        let legacy = vec![
            LegacyProfile {
                name: "设计资料".into(),
                address: "https://files.example.com:8443/design".into(),
                username: "alice".into(),
                drive: "Z".into(),
                revision: 1,
                remember: true,
                auto: true,
            },
            LegacyProfile {
                name: "设计资料备用".into(),
                address: "https://files.example.com:8443/design".into(),
                username: "alice".into(),
                drive: "Y".into(),
                revision: 2,
                remember: true,
                auto: false,
            },
        ];
        let (servers, _) = migrate_legacy_profiles(&legacy, 500).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].mounts.len(), 2);
        assert_eq!(servers[0].mounts[0].path, "/design");
        assert_eq!(servers[0].mounts[1].path, "/design");
    }
    #[test]
    fn migrates_legacy_profiles_by_server() {
        let legacy = vec![
            LegacyProfile {
                name: "设计资料库".into(),
                address: "https://files.example.com:8443/design".into(),
                username: "alice".into(),
                drive: "Z".into(),
                revision: 100,
                remember: true,
                auto: true,
            },
            LegacyProfile {
                name: "团队共享".into(),
                address: "https://files.example.com:8443/team".into(),
                username: "alice".into(),
                drive: "Y".into(),
                revision: 101,
                remember: true,
                auto: false,
            },
            LegacyProfile {
                name: "外部盘".into(),
                address: "https://other.example.com/files".into(),
                username: "bob".into(),
                drive: "X".into(),
                revision: 0,
                remember: false,
                auto: false,
            },
        ];
        let (servers, keys) = migrate_legacy_profiles(&legacy, 500).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].base_url, "https://files.example.com:8443");
        assert_eq!(servers[0].mounts.len(), 2);
        assert_eq!(servers[0].mounts[0].path, "/design");
        assert_eq!(servers[0].mounts[1].path, "/team");
        assert!(servers[0].remember);
        assert_eq!(keys[0].1.len(), 2);
        assert_eq!(servers[1].mounts.len(), 1);
        assert!(!servers[1].remember);
        assert!(keys[1].1.is_empty());
    }
    #[test]
    fn no_password_in_config_and_auto_requires_remember() {
        assert!(!serde_json::to_string(&demo_server())
            .unwrap()
            .contains("password"));
        let mut s = demo_server();
        s.remember = false;
        assert!(s.validate().is_err());
    }
    #[test]
    fn language_defaults_to_windows_and_preserves_explicit_choices() {
        use Language::*;
        let old: AppSettings = serde_json::from_str(r#"{"autoReconnect":false}"#).unwrap();
        assert_eq!(old.language, None);
        assert_eq!(old.language.unwrap_or_default(), System);
        for id in [0x0804, 0x0404, 0x0c04, 0x1004] {
            assert_eq!(Language::from_lang_id(id), Chinese);
        }
        for id in [0, 0x0409, 0x040c, 0x0411] {
            assert_eq!(Language::from_lang_id(id), English);
        }
        for (code, mode) in [("en", English), ("zh-CN", Chinese), ("system", System)] {
            let settings: AppSettings = serde_json::from_value(serde_json::json!({"language":code})).unwrap();
            assert_eq!(settings.language, Some(mode));
            assert_eq!(serde_json::to_value(settings).unwrap()["language"], code);
        }
    }

    #[test]
    fn settings_validation_and_backoff() {
        let mut s = AppSettings::default();
        assert!(s.validate().is_ok());
        assert_eq!(s.retry_delay_secs(0), Some(5));
        assert_eq!(s.retry_delay_secs(1), Some(15));
        assert_eq!(s.retry_delay_secs(2), Some(45));
        assert_eq!(s.retry_delay_secs(3), Some(135));
        assert_eq!(s.retry_delay_secs(4), Some(405));
        assert_eq!(s.retry_delay_secs(5), None);
        s.max_retries = 0;
        assert_eq!(s.retry_delay_secs(0), None);
        s.check_interval_secs = 5;
        assert!(s.validate().is_err());
        s.check_interval_secs = 60;
        s.log_limit = 20;
        assert!(s.validate().is_err());
    }
}
