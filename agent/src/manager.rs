use crate::{model::*, native::*};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    io::Write,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

pub type Shared = Arc<Mutex<Manager>>;

#[derive(Default)]
pub struct Manager {
    file: PathBuf,
    settings_file: PathBuf,
    settings: AppSettings,
    settings_version: u64,
    servers: Vec<Server>,
    paused: HashSet<String>,
    exhausted: HashSet<String>,
    blocked: HashSet<String>,
    changing: bool,
    busy: HashSet<String>,
    active_workers: usize,
    retry: HashMap<String, (usize, Instant)>,
    errors: HashMap<String, String>,
    logs: VecDeque<Value>,
    pending_cache_clear: bool,
    next_poll_at: Option<Instant>,
    cached_cache: Option<(Instant, CacheInfo)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wake {
    Update,
    Tick,
    Network,
    Resume,
}

pub fn lock(owner: &Shared) -> std::sync::MutexGuard<'_, Manager> {
    owner.lock().unwrap_or_else(|e| e.into_inner())
}

trait Settings {
    fn inspect(&self, m: &ResolvedMount) -> Res<&'static str>;
    fn verify_key(&self, key: &str) -> Res<()>;
    fn lookup_key(&self, key: &str) -> SecretLookup;
    fn write_key(&self, key: &str, username: &str, password: &str) -> Res<()>;
    fn remove_key(&self, key: &str) -> Res<()>;
    fn register(&self, enabled: bool, minimized: bool) -> Res<()>;
    fn snapshot_startup(&self) -> Res<StartupSnapshot>;
    fn restore_startup(&self, snap: &StartupSnapshot) -> Res<()>;
}

struct Windows;
impl Settings for Windows {
    fn inspect(&self, m: &ResolvedMount) -> Res<&'static str> {
        state(m)
    }
    fn verify_key(&self, key: &str) -> Res<()> {
        secret_by_key(key).map(drop)
    }
    fn lookup_key(&self, key: &str) -> SecretLookup {
        lookup_secret_string_by_key(key)
    }
    fn write_key(&self, key: &str, username: &str, password: &str) -> Res<()> {
        store_by_key(key, username, password)
    }
    fn remove_key(&self, key: &str) -> Res<()> {
        forget_by_key(key)
    }
    fn register(&self, enabled: bool, minimized: bool) -> Res<()> {
        startup(enabled, minimized)
    }
    fn snapshot_startup(&self) -> Res<StartupSnapshot> {
        read_startup_snapshot()
    }
    fn restore_startup(&self, snap: &StartupSnapshot) -> Res<()> {
        restore_startup_snapshot(snap)
    }
}

struct WorkerGuard {
    owner: Shared,
    drives: Vec<String>,
}
impl WorkerGuard {
    fn new(owner: Shared, drives: Vec<String>) -> Self {
        Self { owner, drives }
    }
    /// Atomically removes `drive` from `m.busy` and this guard's pending list
    /// while the caller already holds `&mut Manager` (R2-M01).
    fn finish_drive(&mut self, m: &mut Manager, drive: &str) {
        self.drives.retain(|d| d != drive);
        m.busy.remove(drive);
    }
}
impl Drop for WorkerGuard {
    fn drop(&mut self) {
        {
            let mut m = lock(&self.owner);
            for d in &self.drives {
                m.busy.remove(d);
            }
            m.active_workers = m.active_workers.saturating_sub(1);
        }
        crate::signal(Wake::Tick);
    }
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn commit_json<T: serde::Serialize + ?Sized>(file: &PathBuf, value: &T) -> Res<()> {
    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("tmp");
    let save = || -> std::io::Result<()> {
        let mut out = fs::File::create(&tmp)?;
        out.write_all(&data)?;
        out.sync_all()?;
        drop(out);
        for _ in 0..3 {
            match fs::rename(&tmp, file) {
                Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => {
                    thread::sleep(Duration::from_millis(50))
                }
                result => return result,
            }
        }
        fs::rename(&tmp, file)
    };
    save().map_err(|e| {
        let _ = fs::remove_file(tmp);
        e.to_string()
    })
}

fn load_servers(file: &PathBuf) -> Res<Option<Vec<Server>>> {
    let data = match fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        r => r.map_err(|e| e.to_string())?,
    };
    let mut store: ServerStore =
        serde_json::from_slice(&data).map_err(|e| format!("无法读取服务器配置，原文件未修改。{e}"))?;
    if store.version != 2 {
        return Err(format!(
            "不支持的服务器配置版本（v{}），请升级 WebDAV Drive 后再打开",
            store.version
        ));
    }
    for s in &mut store.servers {
        s.normalize()?;
    }
    validate_servers(&store.servers)?;
    Ok(Some(store.servers))
}

fn commit_servers(file: &PathBuf, servers: &[Server]) -> Res<()> {
    validate_servers(servers)?;
    let store = ServerStore {
        version: 2,
        servers: servers.to_vec(),
    };
    commit_json(file, &store)
}

fn rollback_written_keys(ops: &dyn Settings, keys: &[String]) -> Option<String> {
    let mut errs = Vec::new();
    for k in keys {
        if let Err(e) = ops.remove_key(k) {
            errs.push(format!("{k}: {e}"));
        }
    }
    if errs.is_empty() {
        None
    } else {
        Some(errs.join("; "))
    }
}

fn load_or_migrate_servers(
    servers_file: &PathBuf,
    legacy_file: &PathBuf,
    ops: &dyn Settings,
) -> Res<(Vec<Server>, Option<String>)> {
    if let Some(servers) = load_servers(servers_file)? {
        return Ok((servers, None));
    }
    let legacy_data = match fs::read(legacy_file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), None)),
        r => r.map_err(|e| e.to_string())?,
    };
    let legacy: Vec<LegacyProfile> = serde_json::from_slice(&legacy_data)
        .map_err(|e| format!("无法读取旧版配置 profiles.json，原文件未修改。{e}"))?;
    if legacy.is_empty() {
        return Ok((Vec::new(), None));
    }
    let (mut servers, cred_sources) = migrate_legacy_profiles(&legacy, stamp())?;
    let mut written_keys: Vec<String> = Vec::new();
    let mut missing_creds = 0usize;
    let mut conflict_servers: Vec<String> = Vec::new();
    let mut read_error_servers: Vec<String> = Vec::new();

    for (server, (_, legacy_keys)) in servers.iter_mut().zip(cred_sources.iter()) {
        if !server.remember {
            continue;
        }
        let mut found: Vec<Zeroizing<String>> = Vec::new();
        let mut had_read_err = false;
        for old_key in legacy_keys {
            match ops.lookup_key(old_key) {
                SecretLookup::Found(pass) => found.push(pass),
                SecretLookup::NotFound => {}
                SecretLookup::Error(_) => had_read_err = true,
            }
        }
        if had_read_err {
            server.revision = 0;
            read_error_servers.push(server.name.clone());
            continue;
        }
        if found.is_empty() {
            server.revision = 0;
            missing_creds += 1;
            continue;
        }
        let all_equal = found.iter().all(|p| **p == *found[0]);
        if !all_equal {
            // Do not pick an arbitrary password when legacy drives saved different passwords (H-01).
            server.revision = 0;
            conflict_servers.push(server.name.clone());
            continue;
        }
        let key = server.cred_key();
        if let Err(e) = ops.write_key(&key, &server.username, &found[0]) {
            let rb = rollback_written_keys(ops, &written_keys);
            return Err(match rb {
                Some(re) => format!("迁移服务器凭据失败：{e}；且已写新凭据回滚失败：{re}"),
                None => format!("迁移服务器凭据失败：{e}"),
            });
        }
        if let Err(e) = ops.verify_key(&key) {
            written_keys.push(key);
            let rb = rollback_written_keys(ops, &written_keys);
            return Err(match rb {
                Some(re) => format!("校验迁移后的凭据失败：{e}；且回滚失败：{re}"),
                None => format!("校验迁移后的凭据失败：{e}"),
            });
        }
        written_keys.push(key);
    }

    if let Err(e) = commit_servers(servers_file, &servers) {
        let rb = rollback_written_keys(ops, &written_keys);
        return Err(match rb {
            Some(re) => format!("写入新版服务器配置失败：{e}；且新凭据回滚失败：{re}"),
            None => format!("写入新版服务器配置失败：{e}"),
        });
    }

    // Preserve legacy Windows Credential keys for lossless rollback to 3.1.0 (H-01).
    let mount_count: usize = servers.iter().map(|s| s.mounts.len()).sum();
    let mut notice = format!(
        "已自动从 3.1.x 配置合并迁移 {} 台服务器（共 {} 个盘符映射，旧版配置与凭据已保留备份）",
        servers.len(),
        mount_count
    );
    if !conflict_servers.is_empty() {
        notice.push_str(&format!(
            "；注意：「{}」下旧连接保存了不同密码，请在编辑服务器时重新填写统一密码",
            conflict_servers.join("、")
        ));
    }
    if !read_error_servers.is_empty() {
        notice.push_str(&format!(
            "；注意：「{}」的旧凭据读取受限，请在编辑服务器时重新填写密码",
            read_error_servers.join("、")
        ));
    }
    if missing_creds > 0 {
        notice.push_str(&format!(
            "；另有 {missing_creds} 台未找到旧凭据，连接前请在编辑服务器时重新填写密码"
        ));
    }
    Ok((servers, Some(notice)))
}

fn load_or_init_settings(file: &PathBuf, startup: &StartupInfo) -> Res<AppSettings> {
    match fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut s = AppSettings::default();
            if startup.read_error.is_none() && startup.registered {
                s.autostart = true;
                s.start_minimized = startup.minimized;
            }
            if startup.read_error.is_none() {
                commit_settings(file, &s)
                    .map_err(|e| format!("初始化设置文件失败：{e}"))?;
            }
            Ok(s)
        }
        Ok(data) => {
            let s: AppSettings = serde_json::from_slice(&data)
                .map_err(|e| format!("无法读取设置文件，原文件未修改。{e}"))?;
            s.validate()?;
            Ok(s)
        }
        Err(e) => Err(e.to_string()),
    }
}

fn commit_settings(file: &PathBuf, settings: &AppSettings) -> Res<()> {
    settings.validate()?;
    commit_json(file, settings)
}

impl Manager {
    pub fn init() -> Res<Shared> {
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("未找到本地应用目录")?)
            .join("WebDAVDrive3");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join("servers.json");
        let legacy_file = dir.join("profiles.json");
        let had_servers_file = file.exists();
        let (servers, migration_note) = load_or_migrate_servers(&file, &legacy_file, &Windows)
            .map_err(|e| {
                let target = if had_servers_file || !legacy_file.exists() {
                    &file
                } else {
                    &legacy_file
                };
                format!("{e}\n请检查或备份后移走 {}，再重新启动。", target.display())
            })?;
        let settings_file = dir.join("settings.json");
        let startup = startup_info();
        let settings = load_or_init_settings(&settings_file, &startup).map_err(|e| {
            format!(
                "{e}\n请检查或备份后移走 {}，再重新启动。",
                settings_file.display()
            )
        })?;
        let mut m = Self {
            file,
            settings_file,
            settings,
            settings_version: 1,
            servers,
            ..Default::default()
        };
        if let Some(note) = migration_note {
            m.log(note);
        }
        Ok(Arc::new(Mutex::new(m)))
    }

    pub fn log(&mut self, msg: String) {
        self.push_log(json!({"time":stamp(),"message":msg}));
    }

    fn push_log(&mut self, entry: Value) {
        self.logs.push_front(entry);
        let limit = self.settings.log_limit.max(50);
        self.logs.truncate(limit);
    }

    fn all_mounts(&self) -> Vec<ResolvedMount> {
        self.servers.iter().flat_map(Server::resolved_mounts).collect()
    }

    fn find_mount(&self, drive: &str) -> Option<ResolvedMount> {
        for s in &self.servers {
            if let Some(m) = s.mounts.iter().find(|m| m.drive == drive) {
                return s.resolve(m).ok();
            }
        }
        None
    }

    fn reset(&mut self, d: &str) {
        self.paused.remove(d);
        self.exhausted.remove(d);
        self.blocked.remove(d);
        self.retry.remove(d);
        self.errors.remove(d);
    }

    fn save_server(
        owner: &Shared,
        ops: &dyn Settings,
        existing_id: &str,
        mut candidate: Server,
        password: &str,
    ) -> Res<String> {
        let (file, current_servers, auto_reconnect) = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst) || m.changing {
                return Err("请等待当前操作完成".into());
            }
            // Reject if any involved drive is busy.
            let prev = m.servers.iter().find(|s| s.id == existing_id);
            if !existing_id.is_empty() && prev.is_none() {
                return Err("服务器不存在，请刷新".into());
            }
            if let Some(p) = prev {
                if p.mounts.iter().any(|x| m.busy.contains(&x.drive)) {
                    return Err("请等待该服务器当前挂载操作完成".into());
                }
            }
            if candidate
                .mounts
                .iter()
                .any(|x| m.busy.contains(&x.drive.trim().to_ascii_uppercase()))
            {
                return Err("目标盘符正在处理中，请稍候".into());
            }
            m.changing = true;
            (
                m.file.clone(),
                m.servers.clone(),
                m.settings.auto_reconnect,
            )
        };

        let mut next_servers = current_servers.clone();
        let prev = current_servers
            .iter()
            .find(|s| s.id == existing_id)
            .cloned();

        let outcome = (|| -> Res<(String, Vec<String>, bool)> {
            if existing_id.is_empty() {
                let mut id = format!("srv-{}", stamp());
                while current_servers.iter().any(|s| s.id == id) {
                    id.push('x');
                }
                candidate.id = id;
            } else {
                candidate.id = existing_id.to_owned();
            }
            candidate.revision = 0;
            candidate.normalize()?;
            candidate.validate()?;

            let credentials_changed = prev.as_ref().is_some_and(|p| {
                p.base_url != candidate.base_url
                    || p.username != candidate.username
                    || p.remember != candidate.remember
                    || !password.is_empty()
            });

            // Per-mount online safety checks: allow adding/editing offline mounts while
            // sibling mounts stay online, but forbid changing shared credentials/login while any mount is online (H-04).
            if let Some(p) = &prev {
                for old_m in &p.mounts {
                    let matched = candidate.mounts.iter().find(|nm| nm.drive == old_m.drive);
                    let mount_target_changed =
                        matched.is_none() || matched.is_some_and(|nm| nm.path != old_m.path);
                    if credentials_changed || mount_target_changed {
                        let resolved = p.resolve(old_m)?;
                        if matches!(ops.inspect(&resolved)?, "online" | "stale") {
                            return Err(format!(
                                "请先断开 {}:（{}）后再修改服务器登录凭据或该目录映射",
                                old_m.drive, old_m.name
                            ));
                        }
                    }
                }
            }

            // Check that every newly added or re-targeted drive is currently offline.
            for new_m in &candidate.mounts {
                let unchanged_existing = !credentials_changed
                    && prev.as_ref().is_some_and(|p| {
                        p.mounts
                            .iter()
                            .any(|om| om.drive == new_m.drive && om.path == new_m.path)
                    });
                if !unchanged_existing {
                    let resolved = candidate.resolve(new_m)?;
                    if !matches!(ops.inspect(&resolved)?, "offline") {
                        return Err(format!("盘符 {}: 已在使用，请选择其他盘符", new_m.drive));
                    }
                }
            }

            let mut created_key: Option<String> = None;
            if candidate.remember {
                if password.is_empty() {
                    let before = prev
                        .as_ref()
                        .filter(|p| p.remember && p.same_login(&candidate))
                        .ok_or("请填写密码，修改服务器地址或用户名时需重新输入")?;
                    ops.verify_key(&before.cred_key())?;
                    candidate.revision = before.revision;
                } else {
                    candidate.revision = stamp()
                        .max(prev.as_ref().map_or(0, |p| p.revision.saturating_add(1)));
                    created_key = Some(candidate.cred_key());
                }
            }

            if let Some(pos) = next_servers.iter().position(|s| s.id == existing_id) {
                next_servers[pos] = candidate.clone();
            } else {
                next_servers.push(candidate.clone());
            }
            validate_servers(&next_servers)?;

            if let Some(key) = &created_key {
                ops.write_key(key, &candidate.username, password)?;
            }
            if let Err(e) = commit_servers(&file, &next_servers) {
                if let Some(key) = &created_key {
                    if let Err(clean) = ops.remove_key(key) {
                        return Err(format!("{e}，新凭据回滚失败：{clean}"));
                    }
                }
                return Err(e);
            }

            let mut notice = if prev.is_some() {
                format!("服务器「{}」配置已更新", candidate.name)
            } else {
                format!(
                    "已添加服务器「{}」（{} 个盘符映射）",
                    candidate.name,
                    candidate.mounts.len()
                )
            };

            if let Some(before) = &prev {
                let old_key = before.cred_key();
                let still_used = candidate.remember && candidate.cred_key() == old_key;
                if before.remember && !still_used {
                    if let Err(e) = ops.remove_key(&old_key) {
                        notice.push_str(&format!("，旧凭据清理失败 {e}"));
                    }
                }
            }

            let mut reset_drives = Vec::new();
            if let Some(before) = &prev {
                for om in &before.mounts {
                    let unchanged = !credentials_changed
                        && candidate
                            .mounts
                            .iter()
                            .any(|nm| nm.drive == om.drive && nm.path == om.path && nm.auto == om.auto);
                    if !unchanged {
                        reset_drives.push(om.drive.clone());
                    }
                }
            }
            let enabled_auto = candidate.mounts.iter().any(|nm| {
                nm.auto
                    && (credentials_changed
                        || !prev.as_ref().is_some_and(|p| {
                            p.mounts
                                .iter()
                                .any(|om| om.drive == nm.drive && om.auto)
                        }))
            });
            for nm in &candidate.mounts {
                if !reset_drives.contains(&nm.drive)
                    && !prev
                        .as_ref()
                        .is_some_and(|p| p.mounts.iter().any(|om| om.drive == nm.drive))
                {
                    reset_drives.push(nm.drive.clone());
                }
            }
            Ok((notice, reset_drives, enabled_auto))
        })();

        let mut wake = Wake::Update;
        let mut m = lock(owner);
        m.changing = false;
        let ret = match outcome {
            Ok((msg, reset_drives, enabled_auto)) => {
                m.servers = next_servers;
                for d in reset_drives {
                    m.reset(&d);
                }
                if enabled_auto && auto_reconnect {
                    wake = Wake::Tick;
                }
                m.log(msg.clone());
                Ok(msg)
            }
            Err(e) => Err(e),
        };
        drop(m);
        crate::signal(wake);
        ret
    }

    fn delete_server(owner: &Shared, ops: &dyn Settings, server_id: &str) -> Res<String> {
        let (file, current_servers, target) = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst) || m.changing {
                return Err("请等待当前操作完成".into());
            }
            let Some(s) = m.servers.iter().find(|s| s.id == server_id).cloned() else {
                return Err("服务器不存在，请刷新".into());
            };
            if s.mounts.iter().any(|x| m.busy.contains(&x.drive)) {
                return Err("请等待该服务器当前挂载操作完成".into());
            }
            m.changing = true;
            (m.file.clone(), m.servers.clone(), s)
        };

        let mut next_servers = current_servers;
        let outcome = (|| -> Res<String> {
            for mt in &target.mounts {
                let resolved = target.resolve(mt)?;
                if matches!(ops.inspect(&resolved)?, "online" | "stale") {
                    return Err(format!("请先断开 {}:（{}）后再删除服务器", mt.drive, mt.name));
                }
            }
            next_servers.retain(|s| s.id != server_id);
            commit_servers(&file, &next_servers)?;
            let mut notice = format!("已删除服务器「{}」", target.name);
            if target.remember {
                if let Err(e) = ops.remove_key(&target.cred_key()) {
                    notice.push_str(&format!("，凭据清理失败 {e}"));
                }
            }
            Ok(notice)
        })();

        let mut m = lock(owner);
        m.changing = false;
        let ret = match outcome {
            Ok(msg) => {
                m.servers = next_servers;
                for mt in &target.mounts {
                    m.reset(&mt.drive);
                }
                m.log(msg.clone());
                Ok(msg)
            }
            Err(e) => Err(e),
        };
        drop(m);
        crate::signal(Wake::Update);
        ret
    }

    fn delete_mount(owner: &Shared, ops: &dyn Settings, drive: &str) -> Res<String> {
        enum Action {
            DeleteWholeServer {
                file: PathBuf,
                current_servers: Vec<Server>,
                target: Server,
            },
            RemoveSingleMount {
                file: PathBuf,
                current_servers: Vec<Server>,
                updated_server: Server,
                target_mount: Mount,
            },
        }
        // Perform the single-mount vs last-mount check and acquire `changing = true`
        // atomically in ONE lock so no concurrent edit can race between checks (Section 5.2).
        let action = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst)
                || m.changing
                || m.busy.contains(drive)
            {
                return Err("请等待当前操作完成".into());
            }
            let Some(srv) = m
                .servers
                .iter()
                .find(|s| s.mounts.iter().any(|mt| mt.drive == drive))
                .cloned()
            else {
                return Err("盘符映射不存在，请刷新".into());
            };
            if srv.mounts.len() <= 1 {
                if srv.mounts.iter().any(|x| m.busy.contains(&x.drive)) {
                    return Err("请等待该服务器当前挂载操作完成".into());
                }
                m.changing = true;
                Action::DeleteWholeServer {
                    file: m.file.clone(),
                    current_servers: m.servers.clone(),
                    target: srv,
                }
            } else {
                let target_mount = srv
                    .mounts
                    .iter()
                    .find(|mt| mt.drive == drive)
                    .cloned()
                    .unwrap();
                let mut updated_server = srv;
                updated_server.mounts.retain(|mt| mt.drive != drive);
                m.changing = true;
                Action::RemoveSingleMount {
                    file: m.file.clone(),
                    current_servers: m.servers.clone(),
                    updated_server,
                    target_mount,
                }
            }
        };

        match action {
            Action::DeleteWholeServer {
                file,
                mut current_servers,
                target,
            } => {
                let outcome = (|| -> Res<String> {
                    for mt in &target.mounts {
                        let resolved = target.resolve(mt)?;
                        if matches!(ops.inspect(&resolved)?, "online" | "stale") {
                            return Err(format!(
                                "请先断开 {}:（{}）后再删除服务器",
                                mt.drive, mt.name
                            ));
                        }
                    }
                    current_servers.retain(|s| s.id != target.id);
                    commit_servers(&file, &current_servers)?;
                    let mut notice = format!("已删除服务器「{}」", target.name);
                    if target.remember {
                        if let Err(e) = ops.remove_key(&target.cred_key()) {
                            notice.push_str(&format!("，凭据清理失败 {e}"));
                        }
                    }
                    Ok(notice)
                })();
                let mut m = lock(owner);
                m.changing = false;
                let ret = match outcome {
                    Ok(msg) => {
                        m.servers = current_servers;
                        for mt in &target.mounts {
                            m.reset(&mt.drive);
                        }
                        m.log(msg.clone());
                        Ok(msg)
                    }
                    Err(e) => Err(e),
                };
                drop(m);
                crate::signal(Wake::Update);
                ret
            }
            Action::RemoveSingleMount {
                file,
                mut current_servers,
                updated_server,
                target_mount,
            } => {
                let outcome = (|| -> Res<String> {
                    let resolved = updated_server.resolve(&target_mount)?;
                    if matches!(ops.inspect(&resolved)?, "online" | "stale") {
                        return Err("请先断开该驱动器".into());
                    }
                    if let Some(pos) = current_servers
                        .iter()
                        .position(|s| s.id == updated_server.id)
                    {
                        current_servers[pos] = updated_server;
                    }
                    commit_servers(&file, &current_servers)?;
                    Ok(format!("已移除映射 {}:（{}）", drive, target_mount.name))
                })();
                let mut m = lock(owner);
                m.changing = false;
                let ret = match outcome {
                    Ok(msg) => {
                        m.servers = current_servers;
                        m.reset(drive);
                        m.log(msg.clone());
                        Ok(msg)
                    }
                    Err(e) => Err(e),
                };
                drop(m);
                crate::signal(Wake::Update);
                ret
            }
        }
    }

    fn update_settings(
        owner: &Shared,
        ops: &dyn Settings,
        next: AppSettings,
        expected_version: Option<u64>,
    ) -> Res<(String, AppSettings, u64)> {
        next.validate()?;
        let (file, prev) = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst) || m.changing {
                return Err("请等待当前操作完成".into());
            }
            if let Some(exp) = expected_version {
                if exp != m.settings_version {
                    return Err("设置已更新，请刷新后重试".into());
                }
            }
            m.changing = true;
            (m.settings_file.clone(), m.settings.clone())
        };
        let startup_changed = prev.autostart != next.autostart
            || (next.autostart && prev.start_minimized != next.start_minimized);
        let result = (|| -> Res<String> {
            let before_snap = if startup_changed {
                let snap = ops
                    .snapshot_startup()
                    .map_err(|e| format!("读取当前开机启动项失败：{e}"))?;
                ops.register(next.autostart, next.start_minimized)
                    .map_err(|e| format!("更新开机启动项失败：{e}"))?;
                Some(snap)
            } else {
                None
            };
            if let Err(e) = commit_settings(&file, &next) {
                if let Some(snap) = before_snap {
                    if let Err(re) = ops.restore_startup(&snap) {
                        return Err(format!("保存设置失败：{e}；且开机启动项回滚失败：{re}"));
                    }
                }
                return Err(e);
            }
            Ok("设置已保存".into())
        })();
        let mut wake = Wake::Update;
        let mut m = lock(owner);
        m.changing = false;
        match result {
            Ok(msg) => {
                let re_enabled_auto = !prev.auto_reconnect && next.auto_reconnect;
                let retry_changed = prev.max_retries != next.max_retries
                    || prev.retry_base_secs != next.retry_base_secs;
                let interval_changed = prev.check_interval_secs != next.check_interval_secs;
                m.settings = next.clone();
                m.settings_version = m.settings_version.saturating_add(1);
                let version = m.settings_version;
                let limit = m.settings.log_limit.max(50);
                m.logs.truncate(limit);
                if re_enabled_auto {
                    m.retry.clear();
                    m.exhausted.clear();
                    m.next_poll_at = None;
                    wake = Wake::Tick;
                } else if retry_changed {
                    let now = Instant::now();
                    let old_retries: Vec<(String, usize, Instant)> = m
                        .retry
                        .drain()
                        .map(|(d, (attempt, at))| (d, attempt, at))
                        .collect();
                    for (d, attempt, old_at) in old_retries {
                        if next.max_retries == 0 || attempt > next.max_retries {
                            m.exhausted.insert(d);
                        } else if let Some(secs) =
                            next.retry_delay_secs(attempt.saturating_sub(1))
                        {
                            let new_at = old_at.min(now + Duration::from_secs(secs));
                            m.retry.insert(d, (attempt, new_at));
                        } else {
                            m.exhausted.insert(d);
                        }
                    }
                    if next.max_retries > prev.max_retries && !m.exhausted.is_empty() {
                        m.exhausted.clear();
                        if next.auto_reconnect {
                            wake = Wake::Tick;
                        }
                    }
                }
                if interval_changed {
                    let interval = Duration::from_secs(next.check_interval_secs.max(15));
                    if let Some(at) = m.next_poll_at {
                        m.next_poll_at = Some(at.min(Instant::now() + interval));
                    }
                }
                m.log(msg.clone());
                drop(m);
                crate::signal(wake);
                Ok((msg, next, version))
            }
            Err(e) => {
                m.log(format!("保存设置失败：{e}"));
                drop(m);
                crate::signal(Wake::Update);
                Err(e)
            }
        }
    }

    fn sync_startup(owner: &Shared, ops: &dyn Settings) -> Res<String> {
        let (autostart, minimized) = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst) || m.changing {
                return Err("请等待当前操作完成".into());
            }
            m.changing = true;
            (m.settings.autostart, m.settings.start_minimized)
        };
        let result = ops.register(autostart, minimized);
        let mut m = lock(owner);
        m.changing = false;
        let out = match result {
            Ok(()) => {
                let msg = if autostart {
                    "开机启动项已同步为当前程序路径".to_string()
                } else {
                    "已清理残留的开机启动项".to_string()
                };
                m.log(msg.clone());
                Ok(msg)
            }
            Err(e) => {
                let err = format!("同步开机启动项失败：{e}");
                m.log(err.clone());
                Err(err)
            }
        };
        drop(m);
        crate::signal(Wake::Update);
        out
    }

    fn toggle_auto(owner: &Shared, drive: &str, enabled: bool) -> Res<String> {
        let (file, mut next_servers, label) = {
            let mut m = lock(owner);
            if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst)
                || m.changing
                || m.busy.contains(drive)
            {
                return Err("请等待当前操作完成".into());
            }
            let mut found = None;
            for (si, s) in m.servers.iter().enumerate() {
                if let Some(mi) = s.mounts.iter().position(|mt| mt.drive == drive) {
                    found = Some((si, mi));
                    break;
                }
            }
            let Some((si, mi)) = found else {
                return Err("盘符映射不存在，请刷新".into());
            };
            if enabled && !m.servers[si].remember {
                return Err("自动连接需要先在编辑服务器中勾选「记住密码」".into());
            }
            m.changing = true;
            let mut next_servers = m.servers.clone();
            next_servers[si].mounts[mi].auto = enabled;
            let label = next_servers[si].mounts[mi].name.clone();
            (m.file.clone(), next_servers, label)
        };
        let result = commit_servers(&file, &next_servers);
        let mut m = lock(owner);
        m.changing = false;
        match result {
            Ok(()) => {
                m.servers = std::mem::take(&mut next_servers);
                m.reset(drive);
                let trigger_tick = enabled && m.settings.auto_reconnect;
                let action = if enabled { "开启" } else { "关闭" };
                let msg = format!("{drive}: {label} · 已{action}自动连接");
                m.log(msg.clone());
                drop(m);
                crate::signal(if trigger_tick {
                    Wake::Tick
                } else {
                    Wake::Update
                });
                Ok(msg)
            }
            Err(e) => {
                drop(m);
                crate::signal(Wake::Update);
                Err(e)
            }
        }
    }

    fn snapshot(&self, logs: bool) -> Self {
        Self {
            settings: self.settings.clone(),
            settings_version: self.settings_version,
            servers: self.servers.clone(),
            paused: self.paused.clone(),
            blocked: self.blocked.clone(),
            exhausted: self.exhausted.clone(),
            busy: self.busy.clone(),
            errors: self.errors.clone(),
            logs: if logs {
                self.logs.clone()
            } else {
                VecDeque::new()
            },
            ..Default::default()
        }
    }

    fn view(&self) -> Value {
        let servers: Vec<Value> = self
            .servers
            .iter()
            .map(|s| {
                let mounts: Vec<Value> = s
                    .mounts
                    .iter()
                    .map(|mt| {
                        let resolved = s.resolve(mt).ok();
                        let status_str = if self.busy.contains(&mt.drive) {
                            "busy"
                        } else if let Some(rm) = &resolved {
                            state(rm).unwrap_or("unknown")
                        } else {
                            "unknown"
                        };
                        let address = resolved.map(|r| r.address).unwrap_or_default();
                        json!({
                            "name": mt.name,
                            "path": mt.path,
                            "drive": mt.drive,
                            "auto": mt.auto,
                            "address": address,
                            "status": status_str,
                            "paused": self.suspended(&mt.drive),
                            "error": self.errors.get(&mt.drive),
                        })
                    })
                    .collect();
                json!({
                    "id": s.id,
                    "name": s.name,
                    "baseUrl": s.base_url,
                    "username": s.username,
                    "remember": s.remember,
                    "mounts": mounts,
                })
            })
            .collect();
        json!({
            "servers": servers,
            "used": used(),
            "logs": self.logs,
            "settings": self.settings,
            "settingsVersion": self.settings_version,
            "systemLanguage": Language::system(),
        })
    }

    fn endpoint_busy(&self, ep: &Option<String>) -> bool {
        let Some(target) = ep else {
            return false;
        };
        self.all_mounts()
            .iter()
            .any(|q| self.busy.contains(&q.drive) && q.endpoint().as_ref() == Some(target))
    }

    fn prepare_drive(&mut self, drive: &str, down: bool, automatic: bool) {
        // busy prevents recovery while disconnecting. Preserve pause and
        // retry state on failure, shutdown, or a skipped batch item.
        if !down {
            if !automatic {
                self.reset(drive);
            }
            self.errors.remove(drive);
        }
        self.busy.insert(drive.to_owned());
    }

    fn finish_operation(&mut self, mount: &ResolvedMount, down: bool, result: &Res<()>) {
        let drive = &mount.drive;
        let event = match result {
            Ok(()) => {
                self.reset(drive);
                if down {
                    self.paused.insert(drive.clone());
                    "disconnected"
                } else {
                    "connected"
                }
            }
            Err(error) => {
                if !down && mount.auto {
                    self.failed(drive, error);
                }
                self.errors.insert(drive.clone(), error.clone());
                if down {
                    "disconnectFailed"
                } else {
                    "connectFailed"
                }
            }
        };
        self.push_log(json!({
            "time": stamp(), "event": event, "drive": drive,
            "name": mount.name, "error": result.as_ref().err(),
        }));
    }

    fn schedule(
        &mut self,
        this: &Shared,
        p: ResolvedMount,
        pass: Zeroizing<String>,
        action: &str,
        automatic: bool,
    ) -> Res<()> {
        self.schedule_with_spawner(this, p, pass, action, automatic, |job| {
            thread::Builder::new().spawn(job).map(|_| ())
        })
    }

    fn schedule_with_spawner<F>(
        &mut self,
        this: &Shared,
        p: ResolvedMount,
        pass: Zeroizing<String>,
        action: &str,
        automatic: bool,
        spawner: F,
    ) -> Res<()>
    where
        F: FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
    {
        let down = action != "connect";
        let cleanup = action == "cleanup";
        let d = p.drive.clone();
        if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst)
            || self.changing
            || self.active_workers >= 3
            || self.busy.contains(&d)
            || self.endpoint_busy(&p.endpoint())
        {
            return Err("正在处理，请稍候".into());
        }
        if !down && !p.remember && pass.is_empty() {
            return Err("请输入密码".into());
        }
        let saved_state = (
            self.paused.contains(&d),
            self.blocked.contains(&d),
            self.exhausted.contains(&d),
            self.retry.get(&d).copied(),
            self.errors.get(&d).cloned(),
        );
        self.prepare_drive(&d, down, automatic);
        self.active_workers += 1;
        let owner = this.clone();
        let d_move = d.clone();
        // Construct WorkerGuard INSIDE the spawned thread so spawn failure NEVER drops
        // a lock-acquiring guard while the caller still holds `&mut Manager` (R2-H01).
        let spawn_res = spawner(Box::new(move || {
            let mut guard = WorkerGuard::new(owner.clone(), vec![d_move.clone()]);
            let result = if down {
                disconnect(&p, cleanup)
            } else {
                connect(&p, &pass)
            };
            // If shared credential failed, inspect sibling mounts OUTSIDE the lock BEFORE
            // releasing `d_move` from `busy`, then atomically verify & commit all state together!
            let offline_siblings: Vec<ResolvedMount> =
                if let Err(ref e) = result {
                    if !down && shared_cred_error(e) {
                        let candidates: Vec<ResolvedMount> = {
                            let m = lock(&owner);
                            m.servers
                                .iter()
                                .find(|s| s.id == p.server_id && s.cred_key() == p.cred_key)
                                .map(|s| {
                                    s.resolved_mounts()
                                        .into_iter()
                                        .filter(|rm| {
                                            rm.auto
                                                && rm.drive != d_move
                                                && !m.busy.contains(&rm.drive)
                                        })
                                        .collect()
                                })
                                .unwrap_or_default()
                        };
                        candidates
                            .into_iter()
                            .filter(|sib| !matches!(state(sib), Ok("online")))
                            .collect()
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };

            {
                let mut m = lock(&owner);
                m.finish_operation(&p, down, &result);
                if result.is_err() {
                    // Re-verify identity before blocking siblings.
                    for sib in offline_siblings {
                        if !m.busy.contains(&sib.drive)
                            && m.find_mount(&sib.drive).as_ref() == Some(&sib)
                        {
                            m.blocked.insert(sib.drive);
                        }
                    }
                }
                guard.finish_drive(&mut m, &d_move);
            }
            drop(guard);
        }));
        if let Err(e) = spawn_res {
            // Full state rollback on `&mut self` with zero nested locking (R2-H01).
            self.busy.remove(&d);
            self.active_workers = self.active_workers.saturating_sub(1);
            let (was_paused, was_blocked, was_exhausted, prev_retry, prev_err) = saved_state;
            if was_paused {
                self.paused.insert(d.clone());
            } else {
                self.paused.remove(&d);
            }
            if was_blocked {
                self.blocked.insert(d.clone());
            } else {
                self.blocked.remove(&d);
            }
            if was_exhausted {
                self.exhausted.insert(d.clone());
            } else {
                self.exhausted.remove(&d);
            }
            if let Some(r) = prev_retry {
                self.retry.insert(d.clone(), r);
            } else {
                self.retry.remove(&d);
            }
            if let Some(err) = prev_err {
                self.errors.insert(d, err);
            } else {
                self.errors.remove(&d);
            }
            return Err(format!("无法创建后台连接线程：{e}"));
        }
        Ok(())
    }

    fn schedule_server(
        &mut self,
        this: &Shared,
        server_id: &str,
        pass: Zeroizing<String>,
        down: bool,
    ) -> Res<()> {
        self.schedule_server_with_spawner(this, server_id, pass, down, |job| {
            thread::Builder::new().spawn(job).map(|_| ())
        })
    }

    fn schedule_server_with_spawner<F>(
        &mut self,
        this: &Shared,
        server_id: &str,
        pass: Zeroizing<String>,
        down: bool,
        spawner: F,
    ) -> Res<()>
    where
        F: FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
    {
        if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst)
            || self.changing
            || self.active_workers >= 3
        {
            return Err("正在处理，请稍候".into());
        }
        let Some(srv) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            return Err("服务器不存在".into());
        };
        let mounts = srv.resolved_mounts();
        if mounts.is_empty() {
            return Err("该服务器没有可操作的盘符映射".into());
        }
        if !down && !srv.remember && pass.is_empty() {
            return Err("请输入密码".into());
        }
        if mounts.iter().any(|rm| self.busy.contains(&rm.drive))
            || self.endpoint_busy(&srv.endpoint())
        {
            return Err("该服务器正在处理中，请稍候".into());
        }
        let saved_states: Vec<_> = mounts
            .iter()
            .map(|rm| {
                let d = &rm.drive;
                (
                    d.clone(),
                    self.paused.contains(d),
                    self.blocked.contains(d),
                    self.exhausted.contains(d),
                    self.retry.get(d).copied(),
                    self.errors.get(d).cloned(),
                )
            })
            .collect();
        let mut tracked_drives = Vec::with_capacity(mounts.len());
        for rm in &mounts {
            self.prepare_drive(&rm.drive, down, false);
            tracked_drives.push(rm.drive.clone());
        }
        self.active_workers += 1;
        let owner = this.clone();
        let drives_for_thread = tracked_drives.clone();
        let spawn_res = spawner(Box::new(move || {
            let mut guard = WorkerGuard::new(owner.clone(), drives_for_thread);
            let mut abort_auth: Option<String> = None;
            for rm in mounts {
                let d = rm.drive.clone();
                if crate::CLOSING.load(std::sync::atomic::Ordering::SeqCst) {
                    let mut m = lock(&owner);
                    guard.finish_drive(&mut m, &d);
                    continue;
                }
                let cur = state(&rm);
                let skip = if down {
                    !matches!(cur, Ok("online"))
                } else {
                    matches!(cur, Ok("online"))
                };
                if skip {
                    let mut m = lock(&owner);
                    guard.finish_drive(&mut m, &d);
                    continue;
                }
                if let Some(auth_err) = &abort_auth {
                    let mut m = lock(&owner);
                    m.errors.insert(
                        d.clone(),
                        format!("同服务器账号凭据认证失败，已跳过（{auth_err}）"),
                    );
                    if rm.auto {
                        m.blocked.insert(d.clone());
                    }
                    guard.finish_drive(&mut m, &d);
                    continue;
                }
                let result = if down {
                    disconnect(&rm, false)
                } else {
                    connect(&rm, &pass)
                };
                let mut m = lock(&owner);
                m.finish_operation(&rm, down, &result);
                if let Err(e) = result {
                    if !down && shared_cred_error(&e) {
                        abort_auth = Some(e);
                    }
                }
                guard.finish_drive(&mut m, &d);
            }
            drop(guard);
        }));
        if let Err(e) = spawn_res {
            for d in &tracked_drives {
                self.busy.remove(d);
            }
            self.active_workers = self.active_workers.saturating_sub(1);
            for (d, was_paused, was_blocked, was_exhausted, prev_retry, prev_err) in saved_states {
                if was_paused {
                    self.paused.insert(d.clone());
                } else {
                    self.paused.remove(&d);
                }
                if was_blocked {
                    self.blocked.insert(d.clone());
                } else {
                    self.blocked.remove(&d);
                }
                if was_exhausted {
                    self.exhausted.insert(d.clone());
                } else {
                    self.exhausted.remove(&d);
                }
                if let Some(r) = prev_retry {
                    self.retry.insert(d.clone(), r);
                } else {
                    self.retry.remove(&d);
                }
                if let Some(err) = prev_err {
                    self.errors.insert(d, err);
                } else {
                    self.errors.remove(&d);
                }
            }
            return Err(format!("无法创建后台批量线程：{e}"));
        }
        Ok(())
    }
}

impl Manager {
    fn failed(&mut self, d: &str, e: &str) {
        let attempt = self.retry.remove(d).map_or(0, |x| x.0);
        if !transient(e) {
            self.blocked.insert(d.into());
            return;
        }
        if let Some(seconds) = self.settings.retry_delay_secs(attempt) {
            self.retry.insert(
                d.into(),
                (attempt + 1, Instant::now() + Duration::from_secs(seconds)),
            );
        } else {
            self.exhausted.insert(d.into());
        }
    }
    fn suspended(&self, d: &str) -> bool {
        self.paused.contains(d) || self.exhausted.contains(d) || self.blocked.contains(d)
    }
    fn wake(&mut self, w: Wake) {
        if w >= Wake::Network {
            self.retry.clear();
            self.exhausted.clear();
        }
        if w == Wake::Resume && self.settings.auto_reconnect {
            self.paused.clear();
            self.blocked.clear();
        }
    }
    fn eligible(&self, p: &ResolvedMount) -> bool {
        self.settings.auto_reconnect
            && p.auto
            && !self.changing
            && !self.suspended(&p.drive)
            && !self.busy.contains(&p.drive)
            && self.active_workers < 3
            && !self.endpoint_busy(&p.endpoint())
    }
    fn due(&self, p: &ResolvedMount) -> bool {
        self.eligible(p)
            && !self
                .retry
                .get(&p.drive)
                .is_some_and(|(_, at)| *at > Instant::now())
    }
}

fn os_error_code(e: &str) -> Option<u32> {
    e.rsplit_once("(os error ")
        .and_then(|(_, s)| s.strip_suffix(')'))
        .and_then(|c| c.parse::<u32>().ok())
}

/// Only unambiguous shared-credential failures (invalid password / logon failure / bad username)
/// trigger server-wide short-circuiting. Per-folder ACL errors like ERROR_ACCESS_DENIED (5)
/// only affect the specific mount (R2-M02).
fn shared_cred_error(e: &str) -> bool {
    matches!(os_error_code(e), Some(86 | 1326 | 2202))
}

fn transient(e: &str) -> bool {
    if e == "WebClient 启动超时" {
        return true;
    }
    matches!(
        os_error_code(e),
        Some(
            53 | 54
                | 58
                | 59
                | 64
                | 67
                | 121
                | 995
                | 1201
                | 1222
                | 1225
                | 1226
                | 1231
                | 1232
                | 1460
        )
    )
}

pub fn recover(owner: &Shared, w: Wake) {
    let mounts = {
        let mut m = lock(owner);
        if !m.settings.auto_reconnect {
            return;
        }
        m.wake(w);
        let interval = Duration::from_secs(m.settings.check_interval_secs.max(15));
        m.next_poll_at = Some(Instant::now() + interval);
        m.all_mounts()
    };
    for p in mounts {
        if !lock(owner).due(&p) {
            continue;
        }
        let current = state(&p);
        let mut m = lock(owner);
        if m.find_mount(&p.drive).as_ref() != Some(&p) || !m.due(&p) {
            continue;
        }
        match current {
            Ok("offline" | "stale") => {
                let _ = m.schedule(owner, p, Zeroizing::default(), "connect", true);
            }
            Ok("online") => {
                m.retry.remove(&p.drive);
                m.errors.remove(&p.drive);
            }
            _ => {
                m.retry.remove(&p.drive);
            }
        }
    }
}

pub fn next_delay(owner: &Shared) -> Option<Duration> {
    let mut m = lock(owner);
    if !m.settings.auto_reconnect {
        m.next_poll_at = None;
        return None;
    }
    if m.changing {
        return Some(Duration::from_secs(2));
    }
    let interval = Duration::from_secs(m.settings.check_interval_secs.max(15));
    let now = Instant::now();
    let mounts = m.all_mounts();
    let has_eligible = mounts.iter().any(|p| m.eligible(p));
    if !has_eligible {
        m.next_poll_at = None;
        return None;
    }
    let poll_at = *m.next_poll_at.get_or_insert(now + interval);
    let poll_wait = poll_at.saturating_duration_since(now);
    mounts
        .iter()
        .filter(|p| m.eligible(p))
        .map(|p| {
            m.retry
                .get(&p.drive)
                .map(|(_, t)| t.saturating_duration_since(now))
                .unwrap_or(poll_wait)
                .clamp(Duration::from_secs(2), interval)
        })
        .min()
}

pub fn agent_language(owner: &Shared) -> Language {
    lock(owner).settings.language.unwrap_or_default()
}

pub fn is_auto_reconnect_enabled(owner: &Shared) -> bool {
    lock(owner).settings.auto_reconnect
}

pub fn resume_all(owner: &Shared) -> Res<String> {
    let mut m = lock(owner);
    if !m.settings.auto_reconnect {
        return Err("全局自动连接与断线恢复已关闭，请先开启".into());
    }
    m.log("已触发恢复所有自动连接".into());
    drop(m);
    crate::signal(Wake::Resume);
    Ok("正在恢复所有自动连接".into())
}

pub fn take_pending_cache_clear(owner: &Shared) -> bool {
    let mut m = lock(owner);
    std::mem::take(&mut m.pending_cache_clear)
}

pub fn invalidate_cache_stats(owner: &Shared) {
    lock(owner).cached_cache = None;
}

pub fn handle(owner: &Shared, mut v: Value) -> Res<Value> {
    let pass = Zeroizing::new(match v["password"].take() {
        Value::String(s) => s,
        _ => String::new(),
    });
    let op = v["op"].as_str().ok_or("操作无效")?;
    let drive = v["drive"].as_str().unwrap_or("");
    let server_id = v["serverId"].as_str().unwrap_or("");

    if op == "probe" {
        let base_url = v["baseUrl"]
            .as_str()
            .or_else(|| v["address"].as_str())
            .ok_or("请输入服务器地址")?;
        return Ok(json!({"message": probe_url(base_url)?}));
    }

    if op == "browse" {
        let base_url = v["baseUrl"].as_str().ok_or("请输入服务器地址")?;
        let browse_path = v["path"].as_str().unwrap_or("/");
        let username = v["username"].as_str().unwrap_or("").trim().to_owned();
        let allow_insecure_http = v["allowInsecureHttp"] == true;
        let norm_base = normalize_base_url(base_url)?;
        let (effective_pass, using_saved_cred) = if !pass.is_empty() {
            (pass, false)
        } else if !server_id.is_empty() {
            let stored_key = {
                let m = lock(owner);
                m.servers
                    .iter()
                    .find(|s| {
                        s.id == server_id
                            && s.remember
                            && s.base_url == norm_base
                            && s.username == username
                    })
                    .map(Server::cred_key)
            };
            if let Some(key) = stored_key {
                (secret_string_by_key(&key)?, true)
            } else {
                (Zeroizing::new(String::new()), false)
            }
        } else {
            (Zeroizing::new(String::new()), false)
        };
        let res = browse_folders(
            &norm_base,
            browse_path,
            &username,
            &effective_pass,
            using_saved_cred,
            allow_insecure_http,
        )?;
        return Ok(json!(res));
    }

    let msg = match op {
        "list" => {
            let snapshot = lock(owner).snapshot(v["logs"] == true);
            return Ok(snapshot.view());
        }
        "save_server" => {
            let server = serde_json::from_value::<Server>(v["server"].clone())
                .map_err(|_| "请检查服务器与目录映射信息".to_string())?;
            Manager::save_server(owner, &Windows, server_id, server, &pass)?
        }
        "delete_server" => Manager::delete_server(owner, &Windows, server_id)?,
        "delete_mount" => Manager::delete_mount(owner, &Windows, drive)?,
        "toggle_auto" => {
            let enabled = v["enabled"].as_bool().ok_or("缺少开关状态")?;
            Manager::toggle_auto(owner, drive, enabled)?
        }
        "save_settings" => {
            let next = serde_json::from_value::<AppSettings>(v["settings"].clone())
                .map_err(|_| "设置格式无效".to_string())?;
            let expected = v["expectedSettingsVersion"].as_u64();
            let (message, saved, version) =
                Manager::update_settings(owner, &Windows, next, expected)?;
            return Ok(json!({
                "message": message,
                "settings": saved,
                "settingsVersion": version,
                "systemLanguage": Language::system(),
            }));
        }
        "sync_startup" => Manager::sync_startup(owner, &Windows)?,
        "diagnostics" => {
            let force_cache = v["refreshCache"] == true;
            let (data_dir, pending_cache_clear, settings, settings_version, cached) = {
                let m = lock(owner);
                let cached = if !force_cache {
                    m.cached_cache
                        .as_ref()
                        .filter(|(at, _)| at.elapsed() < Duration::from_secs(15))
                        .map(|(_, info)| info.clone())
                } else {
                    None
                };
                (
                    m.file
                        .parent()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    m.pending_cache_clear,
                    m.settings.clone(),
                    m.settings_version,
                    cached,
                )
            };
            let webclient = webclient_status();
            let startup = startup_info();
            let cache = if let Some(c) = cached {
                c
            } else {
                let fresh = inspect_cache();
                lock(owner).cached_cache = Some((Instant::now(), fresh.clone()));
                fresh
            };
            return Ok(json!({
                "webclient": webclient,
                "startup": startup,
                "dataDir": data_dir,
                "cacheDir": cache.dir,
                "cacheBytes": cache.bytes,
                "cacheClearable": cache.clearable,
                "cacheTruncated": cache.truncated,
                "cacheReason": cache.reason,
                "pendingCacheClear": pending_cache_clear,
                "settings": settings,
                "settingsVersion": settings_version,
                "systemLanguage": Language::system(),
                "version": env!("CARGO_PKG_VERSION"),
                "projectUrl": PROJECT_URL,
            }));
        }
        "open_project_url" => {
            open_project_url()?;
            String::new()
        }
        "start_webclient" => match start_webclient_explicit() {
            Ok(info) => {
                let msg = info.detail.clone();
                lock(owner).log(format!("WebClient 检查：{msg}"));
                return Ok(json!({"webclient": info, "message": msg}));
            }
            Err(e) => {
                let current = webclient_status();
                lock(owner).log(format!("WebClient 启动未完成：{e}"));
                return Ok(json!({"webclient": current, "error": e}));
            }
        },
        "open_data_dir" => {
            let dir = lock(owner)
                .file
                .parent()
                .map(PathBuf::from)
                .ok_or("未找到配置目录")?;
            Command::new("explorer.exe")
                .arg(dir)
                .spawn()
                .map_err(|e| e.to_string())?;
            String::new()
        }
        "schedule_cache_clear" => {
            let cache = inspect_cache();
            if !cache.clearable {
                return Err(if cache.reason.is_empty() {
                    "当前目录不支持自动清理界面缓存".into()
                } else {
                    cache.reason
                });
            }
            let mut m = lock(owner);
            m.pending_cache_clear = true;
            m.log("已安排在关闭管理窗口后清理 WebView2 磁盘缓存".into());
            return Ok(json!({
                "pendingCacheClear": true,
                "message": "已安排清理，关闭管理窗口后将自动清理磁盘缓存"
            }));
        }
        "resume_auto" => resume_all(owner)?,
        "clear_logs" => {
            lock(owner).logs.clear();
            "活动日志已清空".into()
        }
        "connect_server" | "disconnect_server" => {
            let mut m = lock(owner);
            m.schedule_server(owner, server_id, pass, op == "disconnect_server")?;
            String::new()
        }
        "open" | "connect" | "disconnect" | "cleanup" => {
            let mut m = lock(owner);
            let p = m.find_mount(drive).ok_or("盘符映射不存在")?;
            if op == "open" {
                drop(m);
                if state(&p)? != "online" {
                    return Err("盘符未连接".into());
                }
                Command::new("explorer.exe")
                    .arg(format!("{}:\\", drive))
                    .spawn()
                    .map_err(|e| e.to_string())?;
            } else {
                m.schedule(owner, p, pass, op, false)?;
            }
            String::new()
        }
        _ => return Err("操作无效".into()),
    };
    Ok(json!({"message": msg}))
}

impl Manager {
    pub fn working(&self) -> bool {
        self.changing || !self.busy.is_empty() || self.active_workers > 0 || crate::is_cache_cleaning()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        keys: std::cell::RefCell<HashMap<String, String>>,
        unreadable_keys: std::cell::RefCell<HashSet<String>>,
        online_drives: std::cell::RefCell<HashSet<String>>,
        reg_value: std::cell::RefCell<StartupSnapshot>,
        register_calls: std::cell::Cell<usize>,
        fail_restore: std::cell::Cell<bool>,
    }
    impl Default for Fake {
        fn default() -> Self {
            Self {
                keys: Default::default(),
                unreadable_keys: Default::default(),
                online_drives: Default::default(),
                reg_value: std::cell::RefCell::new(StartupSnapshot::Absent),
                register_calls: std::cell::Cell::new(0),
                fail_restore: std::cell::Cell::new(false),
            }
        }
    }
    impl Settings for Fake {
        fn inspect(&self, m: &ResolvedMount) -> Res<&'static str> {
            if self.online_drives.borrow().contains(&m.drive) {
                Ok("online")
            } else {
                Ok("offline")
            }
        }
        fn verify_key(&self, key: &str) -> Res<()> {
            self.keys
                .borrow()
                .contains_key(key)
                .then_some(())
                .ok_or("missing".into())
        }
        fn lookup_key(&self, key: &str) -> SecretLookup {
            if self.unreadable_keys.borrow().contains(key) {
                return SecretLookup::Error("access denied".into());
            }
            match self.keys.borrow().get(key) {
                Some(v) => SecretLookup::Found(Zeroizing::new(v.clone())),
                None => SecretLookup::NotFound,
            }
        }
        fn write_key(&self, key: &str, _username: &str, password: &str) -> Res<()> {
            self.keys
                .borrow_mut()
                .insert(key.to_owned(), password.to_owned());
            Ok(())
        }
        fn remove_key(&self, key: &str) -> Res<()> {
            self.keys.borrow_mut().remove(key);
            Ok(())
        }
        fn register(&self, enabled: bool, minimized: bool) -> Res<()> {
            self.register_calls.set(self.register_calls.get() + 1);
            let next = if enabled {
                let flag = if minimized { "--tray" } else { "--autostart" };
                StartupSnapshot::Present {
                    reg_type: winreg::enums::RegType::REG_SZ,
                    bytes: format!(r#""C:\Current\webdav-agent.exe" {flag}"#).into_bytes(),
                }
            } else {
                StartupSnapshot::Absent
            };
            *self.reg_value.borrow_mut() = next;
            Ok(())
        }
        fn snapshot_startup(&self) -> Res<StartupSnapshot> {
            Ok(self.reg_value.borrow().clone())
        }
        fn restore_startup(&self, snap: &StartupSnapshot) -> Res<()> {
            if self.fail_restore.get() {
                return Err("registry denied".into());
            }
            *self.reg_value.borrow_mut() = snap.clone();
            Ok(())
        }
    }

    #[test]
    fn corrupt_and_unsupported_version_rejected() {
        let f = std::env::temp_dir().join(format!("dav-srv-{}-{}.json", std::process::id(), stamp()));
        commit_servers(&f, &[demo_server()]).unwrap();
        assert_eq!(load_servers(&f).unwrap().unwrap(), vec![demo_server()]);
        // Unsupported future version must fail explicitly (L-03).
        fs::write(&f, br#"{"version":99,"servers":[]}"#).unwrap();
        assert!(load_servers(&f).unwrap_err().contains("v99"));
        fs::write(&f, b"{").unwrap();
        assert!(load_servers(&f).is_err());
        assert_eq!(fs::read(&f).unwrap(), b"{");
        fs::remove_file(f).unwrap();
    }

    #[test]
    fn migrates_legacy_profiles_safely_preserving_old_keys_and_handling_conflicts() {
        let dir = std::env::temp_dir().join(format!("dav-mig-{}-{}", std::process::id(), stamp()));
        fs::create_dir_all(&dir).unwrap();
        let servers_file = dir.join("servers.json");
        let legacy_file = dir.join("profiles.json");
        let legacy = vec![
            LegacyProfile {
                name: "设计".into(),
                address: "https://files.example.com:8443/design".into(),
                username: "alice".into(),
                drive: "Z".into(),
                revision: 11,
                remember: true,
                auto: true,
            },
            LegacyProfile {
                name: "团队".into(),
                address: "https://files.example.com:8443/team".into(),
                username: "alice".into(),
                drive: "Y".into(),
                revision: 12,
                remember: true,
                auto: false,
            },
        ];
        fs::write(&legacy_file, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let fake = Fake::default();
        fake.write_key("WebDAVDrive3/Z/11", "alice", "topsecret")
            .unwrap();
        fake.write_key("WebDAVDrive3/Y/12", "alice", "topsecret")
            .unwrap();

        let (servers, note) = load_or_migrate_servers(&servers_file, &legacy_file, &fake).unwrap();
        assert!(note.unwrap().contains("1 台服务器"));
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].mounts.len(), 2);
        // New shared server key has migrated password AND legacy keys remain intact for rollback (H-01).
        match fake.lookup_key(&servers[0].cred_key()) {
            SecretLookup::Found(p) => assert_eq!(&*p, "topsecret"),
            _ => panic!("expected migrated server credential"),
        }
        assert!(fake.verify_key("WebDAVDrive3/Z/11").is_ok());
        assert!(fake.verify_key("WebDAVDrive3/Y/12").is_ok());

        // Second load reads directly from servers.json without re-migrating.
        let (again, note2) = load_or_migrate_servers(&servers_file, &legacy_file, &fake).unwrap();
        assert!(note2.is_none());
        assert_eq!(again, servers);

        // Now test conflicting passwords in same group: must NOT delete legacy keys or write ambiguous cred!
        fs::remove_file(&servers_file).unwrap();
        let fake_conflict = Fake::default();
        fake_conflict
            .write_key("WebDAVDrive3/Z/11", "alice", "passA")
            .unwrap();
        fake_conflict
            .write_key("WebDAVDrive3/Y/12", "alice", "passB")
            .unwrap();
        let (c_servers, c_note) =
            load_or_migrate_servers(&servers_file, &legacy_file, &fake_conflict).unwrap();
        assert!(c_note.unwrap().contains("保存了不同密码"));
        assert_eq!(c_servers[0].revision, 0);
        assert!(fake_conflict.verify_key("WebDAVDrive3/Z/11").is_ok());
        assert!(fake_conflict.verify_key("WebDAVDrive3/Y/12").is_ok());

        // Test partial read error: must NOT delete legacy keys and must warn!
        fs::remove_file(&servers_file).unwrap();
        let fake_err = Fake::default();
        fake_err
            .write_key("WebDAVDrive3/Z/11", "alice", "passA")
            .unwrap();
        fake_err
            .unreadable_keys
            .borrow_mut()
            .insert("WebDAVDrive3/Y/12".into());
        let (e_servers, e_note) =
            load_or_migrate_servers(&servers_file, &legacy_file, &fake_err).unwrap();
        assert!(e_note.unwrap().contains("读取受限"));
        assert_eq!(e_servers[0].revision, 0);
        assert!(fake_err.verify_key("WebDAVDrive3/Z/11").is_ok());

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn server_save_online_add_mount_and_rollback() {
        let file = std::env::temp_dir().join(format!(
            "dav-server-save-{}-{}.json",
            std::process::id(),
            stamp()
        ));
        let owner = Arc::new(Mutex::new(Manager {
            file: file.clone(),
            ..Default::default()
        }));
        let fake = Fake::default();

        // Create server with 1 mount Z:
        let mut s = demo_server();
        s.id.clear();
        s.mounts.truncate(1);
        Manager::save_server(&owner, &fake, "", s, "pw1").unwrap();
        let saved = load_servers(&file).unwrap().unwrap();
        let id = saved[0].id.clone();
        let orig_key = saved[0].cred_key();
        assert_eq!(fake.keys.borrow().len(), 1);

        // Simulate Z: is currently ONLINE!
        fake.online_drives.borrow_mut().insert("Z".into());

        // Adding a new mount Y: while Z: stays online must SUCCEED without requiring password re-entry!
        let mut expanded = saved[0].clone();
        expanded.mounts.push(Mount {
            name: "团队".into(),
            path: "/team".into(),
            drive: "Y".into(),
            auto: false,
        });
        Manager::save_server(&owner, &fake, &id, expanded.clone(), "").unwrap();
        assert_eq!(load_servers(&file).unwrap().unwrap()[0].mounts.len(), 2);
        assert_eq!(load_servers(&file).unwrap().unwrap()[0].cred_key(), orig_key);

        // Changing base_url, password, or remember while Z: is online must FAIL (H-04)!
        let mut bad_url = expanded.clone();
        bad_url.base_url = "https://other.example.com:8443".into();
        assert!(Manager::save_server(&owner, &fake, &id, bad_url, "pw2").is_err());
        assert!(Manager::save_server(&owner, &fake, &id, expanded.clone(), "pw2").is_err());
        let mut bad_rem = expanded.clone();
        bad_rem.remember = false;
        bad_rem.mounts.iter_mut().for_each(|m| m.auto = false);
        assert!(Manager::save_server(&owner, &fake, &id, bad_rem, "").is_err());
        assert!(fake.verify_key(&orig_key).is_ok());

        // Deleting offline mount Y: while Z: is online must SUCCEED and preserve server credential!
        Manager::delete_mount(&owner, &fake, "Y").unwrap();
        assert_eq!(load_servers(&file).unwrap().unwrap()[0].mounts.len(), 1);
        assert!(fake.verify_key(&orig_key).is_ok());

        // Deleting online mount Z: / server while Z: is online must FAIL!
        assert!(Manager::delete_server(&owner, &fake, &id).is_err());

        // Disconnect Z:, test write failure rollback preserves old credential & removes new credential.
        fake.online_drives.borrow_mut().clear();
        let tmp = file.with_extension("tmp");
        fs::create_dir(&tmp).unwrap();
        let mut renamed = load_servers(&file).unwrap().unwrap().remove(0);
        renamed.name = "新名称".into();
        assert!(Manager::save_server(&owner, &fake, &id, renamed.clone(), "pw2").is_err());
        assert_eq!(fake.keys.borrow().len(), 1);
        assert!(fake.verify_key(&orig_key).is_ok());
        fs::remove_dir(tmp).unwrap();

        // Now delete server cleanly -> removes single shared credential.
        Manager::delete_server(&owner, &fake, &id).unwrap();
        assert!(fake.keys.borrow().is_empty());
        assert!(load_servers(&file).unwrap().unwrap().is_empty());
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn first_init_persists_and_decouples_autostart() {
        let settings_file = std::env::temp_dir().join(format!(
            "dav-first-init-{}-{}.json",
            std::process::id(),
            stamp()
        ));
        let fresh = StartupInfo {
            registered: false,
            path_matches: true,
            minimized: true,
            command: String::new(),
            read_error: None,
        };
        let s = load_or_init_settings(&settings_file, &fresh).unwrap();
        assert!(!s.autostart && s.start_minimized);
        assert!(settings_file.exists());
        let upgrade = StartupInfo {
            registered: true,
            path_matches: true,
            minimized: false,
            command: r#""C:\Old\webdav-agent.exe" --autostart"#.into(),
            read_error: None,
        };
        assert!(!load_or_init_settings(&settings_file, &upgrade).unwrap().autostart);
        fs::remove_file(&settings_file).unwrap();
        let migrated = load_or_init_settings(&settings_file, &upgrade).unwrap();
        assert!(migrated.autostart && !migrated.start_minimized);
        assert!(settings_file.exists());
        fs::remove_file(&settings_file).unwrap();
        let tmp = settings_file.with_extension("tmp");
        fs::create_dir(&tmp).unwrap();
        assert!(load_or_init_settings(&settings_file, &fresh).is_err());
        fs::remove_dir(tmp).unwrap();
    }

    #[test]
    fn app_settings_exact_registry_rollback_and_retry_recalc() {
        let settings_file = std::env::temp_dir().join(format!(
            "dav-app-settings-{}-{}.json",
            std::process::id(),
            stamp()
        ));
        let owner = Arc::new(Mutex::new(Manager {
            settings_file: settings_file.clone(),
            servers: vec![demo_server()],
            ..Default::default()
        }));
        let fake = Fake::default();
        let legacy_snap = StartupSnapshot::Present {
            reg_type: winreg::enums::RegType::REG_SZ,
            bytes: br#""C:\OldDir\webdav-agent.exe" --tray --custom"#.to_vec(),
        };
        *fake.reg_value.borrow_mut() = legacy_snap.clone();
        let tmp = settings_file.with_extension("tmp");
        fs::create_dir(&tmp).unwrap();
        let mut next = AppSettings {
            language: None,
            autostart: true,
            start_minimized: false,
            auto_reconnect: false,
            check_interval_secs: 120,
            retry_base_secs: 10,
            max_retries: 3,
            log_limit: 60,
        };
        assert!(Manager::update_settings(&owner, &fake, next.clone(), None).is_err());
        assert_eq!(*fake.reg_value.borrow(), legacy_snap);
        fake.fail_restore.set(true);
        let err = Manager::update_settings(&owner, &fake, next.clone(), None).unwrap_err();
        assert!(err.contains("回滚失败"));
        fake.fail_restore.set(false);
        *fake.reg_value.borrow_mut() = legacy_snap.clone();
        fs::remove_dir(tmp).unwrap();

        let (_, saved, ver) =
            Manager::update_settings(&owner, &fake, next.clone(), Some(0)).unwrap();
        assert_eq!(saved, next);
        assert_eq!(ver, 1);
        assert!(Manager::update_settings(&owner, &fake, next.clone(), Some(0)).is_err());
        let calls_after_startup = fake.register_calls.get();
        next.log_limit = 300;
        let (_, _, ver2) =
            Manager::update_settings(&owner, &fake, next.clone(), Some(1)).unwrap();
        assert_eq!(ver2, 2);
        assert_eq!(fake.register_calls.get(), calls_after_startup);

        lock(&owner).paused.insert("Z".into());
        assert!(next_delay(&owner).is_none());
        assert!(resume_all(&owner).is_err());
        assert!(lock(&owner).paused.contains("Z"));

        next.auto_reconnect = true;
        Manager::update_settings(&owner, &fake, next.clone(), Some(2)).unwrap();
        {
            let mut m = lock(&owner);
            m.paused.clear();
            m.retry
                .insert("Z".into(), (1, Instant::now() + Duration::from_secs(30)));
        }
        next.max_retries = 0;
        Manager::update_settings(&owner, &fake, next.clone(), Some(3)).unwrap();
        {
            let m = lock(&owner);
            assert!(m.retry.is_empty());
            assert!(m.exhausted.contains("Z"));
        }
        next.max_retries = 5;
        Manager::update_settings(&owner, &fake, next, Some(4)).unwrap();
        assert!(!lock(&owner).exhausted.contains("Z"));
        assert!(next_delay(&owner).is_some());
        {
            let mut m = lock(&owner);
            m.changing = true;
        }
        assert_eq!(next_delay(&owner), Some(Duration::from_secs(2)));
        assert!(lock(&owner).next_poll_at.is_some());
        lock(&owner).changing = false;
        fs::remove_file(settings_file).unwrap();
    }

    #[test]
    fn toggle_auto_requires_remember_and_persists() {
        let file = std::env::temp_dir().join(format!(
            "dav-toggle-{}-{}.json",
            std::process::id(),
            stamp()
        ));
        let mut s = demo_server();
        s.remember = false;
        s.mounts[0].auto = false;
        let owner = Arc::new(Mutex::new(Manager {
            file: file.clone(),
            servers: vec![s],
            ..Default::default()
        }));
        assert!(Manager::toggle_auto(&owner, "Z", true).is_err());
        lock(&owner).servers[0].remember = true;
        Manager::toggle_auto(&owner, "Z", true).unwrap();
        assert!(load_servers(&file).unwrap().unwrap()[0].mounts[0].auto);
        Manager::toggle_auto(&owner, "Z", false).unwrap();
        assert!(!load_servers(&file).unwrap().unwrap()[0].mounts[0].auto);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn idle_sleeps_and_endpoint_backoff() {
        let owner = Arc::new(Mutex::new(Manager::default()));
        assert!(next_delay(&owner).is_none());
        let s = demo_server();
        let m0 = s.resolve(&s.mounts[0]).unwrap();
        let m1 = s.resolve(&s.mounts[1]).unwrap();
        {
            let mut m = lock(&owner);
            m.servers.push(s);
            assert!(m.eligible(&m0));
            m.failed("Z", "network (os error 121)");
            assert!(!m.due(&m0));
            m.wake(Wake::Network);
            assert!(m.due(&m0));
            m.busy.insert("Z".into());
            // Same server endpoint Y: must wait while Z: is busy
            assert!(!m.eligible(&m1));
        }
        assert!(next_delay(&owner).is_none());
    }

    #[test]
    fn retry_and_auth_classification() {
        assert!(transient("unreachable (os error 53)"));
        assert!(!transient("other (os error 530)"));
        assert!(transient("WebClient 启动超时"));
        assert!(!transient("denied (os error 5)"));
        assert!(shared_cred_error("logon failed (os error 1326)"));
        assert!(shared_cred_error("bad pass (os error 86)"));
        assert!(shared_cred_error("bad user (os error 2202)"));
        // Per-folder ACL denied (5) and session conflict (1219) must NOT trigger server-wide auth block (R2-M02).
        assert!(!shared_cred_error("access denied (os error 5)"));
        assert!(!shared_cred_error("session conflict (os error 1219)"));
        assert!(!shared_cred_error("network down (os error 1222)"));
    }

    #[test]
    fn disconnect_only_pauses_successful_drives() {
        let mut m = Manager::default();
        let mounts = demo_server().resolved_mounts();
        let (z, y) = (&mounts[0], &mounts[1]);
        let retry = (2, Instant::now());
        m.retry.insert(z.drive.clone(), retry);
        for mount in &mounts {
            m.prepare_drive(&mount.drive, true, false);
            assert!(m.busy.contains(&mount.drive));
            assert!(!m.suspended(&mount.drive));
        }
        m.finish_operation(z, true, &Err("in use".into()));
        m.finish_operation(y, true, &Ok(()));
        assert!(!m.suspended(&z.drive));
        assert_eq!(m.retry[&z.drive], retry);
        assert!(m.paused.contains(&y.drive));
        assert_eq!(m.logs[1]["event"], "disconnectFailed");
        assert_eq!(m.logs[0]["event"], "disconnected");
        m.prepare_drive(&y.drive, true, false);
        m.finish_operation(y, true, &Err("in use".into()));
        assert!(m.paused.contains(&y.drive));
    }

    #[test]
    fn spawn_failure_does_not_deadlock_and_rolls_back_state() {
        let owner = Arc::new(Mutex::new(Manager {
            servers: vec![demo_server()],
            ..Default::default()
        }));
        let m0 = demo_mount();
        // Single-mount spawn failure must roll back busy/active_workers without deadlocking (R2-H01).
        {
            let mut m = lock(&owner);
            let res = m.schedule_with_spawner(
                &owner,
                m0,
                Zeroizing::default(),
                "connect",
                false,
                |_| Err(std::io::Error::new(std::io::ErrorKind::Other, "spawn failed")),
            );
            assert!(res.is_err());
            assert!(m.busy.is_empty());
            assert_eq!(m.active_workers, 0);
        }
        // Batch server spawn failure must also roll back cleanly without deadlocking (R2-H01).
        {
            let mut m = lock(&owner);
            let res = m.schedule_server_with_spawner(
                &owner,
                "srv-1",
                Zeroizing::default(),
                false,
                |_| Err(std::io::Error::new(std::io::ErrorKind::Other, "spawn failed")),
            );
            assert!(res.is_err());
            assert!(m.busy.is_empty());
            assert_eq!(m.active_workers, 0);
        }
        // Lock remains fully usable afterwards.
        assert!(!lock(&owner).working());
    }
}
