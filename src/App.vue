<script setup lang="ts">
import { version } from "../package.json";
import { t, language, initialLanguage, setLanguage, type Language } from "./composables/useI18n";
import { ref, computed, watch, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Plus, RefreshCw, Eraser, CheckCircle2, AlertCircle } from "@lucide/vue";
import TitleBar from "./components/TitleBar.vue";
import Sidebar from "./components/Sidebar.vue";
import DrivesView from "./components/DrivesView.vue";
import LogsView from "./components/LogsView.vue";
import SettingsView from "./components/SettingsView.vue";
import ServerDrawer from "./components/ServerDrawer.vue";
import ConfirmDialog from "./components/ConfirmDialog.vue";
import { useTheme } from "./composables/useTheme";
import {
  STATUS_LABELS,
  defaultSettings,
  isMountTrouble,
  type AppSettings,
  type ConfirmMode,
  type Diagnostics,
  type FolderItem,
  type LogEntry,
  type MountRow,
  type PageId,
  type ServerDraft,
  type ServerGroup,
  type StartupNotice,
} from "./types";

const { themeMode, setThemeMode, cycleThemeMode } = useTheme();

const servers = ref<ServerGroup[]>([]);
const logs = ref<LogEntry[]>([]);
const used = ref(0);
const settings = ref<AppSettings>(defaultSettings());
const settingsVersion = ref(0);
const settingsSynced = ref(true);
const diag = ref<Diagnostics | null>(null);
const diagStale = ref(false);
const page = ref<PageId>("drives");
const query = ref("");
const filter = ref("全部");
const ready = ref(false);
const fault = ref("");

// Drawer & Confirm modal state
const drawerOpen = ref(false);
const confirmOpen = ref(false);
const confirmMode = ref<ConfirmMode>("");
const targetServerId = ref("");
const targetDrive = ref("");
const targetLabel = ref("");
const password = ref("");
const passwordVisible = ref(false);
const pending = ref(false);
const note = ref("");
const bad = ref(false);
const toast = ref("");
const toastKind = ref<"ok" | "error">("ok");
const menu = ref("");

const draftServer = ref<ServerDraft>(blankServer("Z"));

// Folder browser state inside ServerDrawer
const browserOpen = ref(false);
const browserPath = ref("/");
const browserJump = ref("/");
const browserFolders = ref<FolderItem[]>([]);
const browserTruncated = ref(false);
const browserLoading = ref(false);
const browserError = ref("");
const allowInsecureHttp = ref(false);

let browseSeq = 0;
let dialogSession = 0;

function invalidateBrowse() {
  browseSeq += 1;
  browserLoading.value = false;
  browserFolders.value = [];
  browserError.value = "";
}

watch(
  () => [draftServer.value.baseUrl, draftServer.value.username],
  () => {
    invalidateBrowse();
    allowInsecureHttp.value = false;
  },
);

const allMounts = computed(() =>
  servers.value.flatMap((s) =>
    s.mounts.map((m) => ({
      ...m,
      serverId: s.id,
      serverName: s.name,
      remember: s.remember,
    })),
  ),
);

const onlineCount = computed(
  () => allMounts.value.filter((m) => m.status === "online").length,
);

const editingOriginalServer = computed(() =>
  servers.value.find((s) => s.id === targetServerId.value),
);

const hasLockedMounts = computed(() =>
  draftServer.value.mounts.some((m) => m.locked),
);

function normalizeUrlCompare(raw: string): string {
  return raw.trim().replace(/\/+$/, "");
}

const reusePassword = computed(() => {
  const orig = editingOriginalServer.value;
  return (
    !!orig?.remember &&
    normalizeUrlCompare(orig.baseUrl) ===
      normalizeUrlCompare(draftServer.value.baseUrl) &&
    orig.username === draftServer.value.username.trim()
  );
});

const filters = computed(() => ({
  全部: allMounts.value.length,
  已连接: allMounts.value.filter(
    (r) => r.status === "online" && !isMountTrouble(r),
  ).length,
  未连接: allMounts.value.filter(
    (r) => r.status === "offline" && !isMountTrouble(r),
  ).length,
  需处理: allMounts.value.filter(isMountTrouble).length,
}));

const autoEnabledCount = computed(
  () => allMounts.value.filter((r) => r.auto).length,
);

const hasRecoverableAuto = computed(() =>
  allMounts.value.some(
    (r) => r.auto && (r.paused || r.status !== "online") && r.status !== "busy",
  ),
);

const filteredServers = computed(() => {
  const q = query.value.trim().toLowerCase();
  const out: Array<ServerGroup & { filteredMounts: MountRow[] }> = [];
  for (const s of servers.value) {
    const serverMatchesQuery =
      !q ||
      [s.name, s.baseUrl, s.username].some((v) => v.toLowerCase().includes(q));
    const matched = s.mounts.filter((r) => {
      const statusOk =
        filter.value === "全部" ||
        (filter.value === "需处理"
          ? isMountTrouble(r)
          : !isMountTrouble(r) && STATUS_LABELS[r.status] === filter.value);
      if (!statusOk) return false;
      if (serverMatchesQuery) return true;
      return [r.name, r.drive, r.path, r.address].some((v) =>
        v.toLowerCase().includes(q),
      );
    });
    if (matched.length > 0) {
      out.push({ ...s, filteredMounts: matched });
    }
  }
  return out;
});

function externalUsedDrives(excludeServerId = ""): Set<string> {
  const taken = new Set<string>();
  for (let i = 0; i < 26; i++) {
    if (used.value & (1 << i)) {
      taken.add(String.fromCharCode(65 + i));
    }
  }
  for (const s of servers.value) {
    if (s.id === excludeServerId) continue;
    for (const m of s.mounts) {
      taken.add(m.drive);
    }
  }
  return taken;
}

function availableDrivesForRow(rowIdx: number): string[] {
  const taken = externalUsedDrives(targetServerId.value);
  const currentDrive = draftServer.value.mounts[rowIdx]?.drive || "";
  const siblingDrives = new Set(
    draftServer.value.mounts
      .filter((_, i) => i !== rowIdx)
      .map((m) => m.drive),
  );
  // Existing mounts on the edited server keep their own drive selectable only when online/stale (not occupied by another target, L-01).
  const ownActiveDrives = new Set(
    editingOriginalServer.value?.mounts
      .filter((m) => m.status === "online" || m.status === "stale")
      .map((m) => m.drive) || [],
  );
  return Array.from("ZYXWVUTSRQPONMLKJIHGFEDCBA").filter((d) => {
    if (d === currentDrive) return true;
    if (siblingDrives.has(d)) return false;
    if (ownActiveDrives.has(d)) return true;
    return !taken.has(d);
  });
}

const nextFreeDrive = computed(() => {
  const taken = externalUsedDrives(targetServerId.value);
  for (const m of draftServer.value.mounts) {
    taken.add(m.drive);
  }
  return (
    Array.from("ZYXWVUTSRQPONMLKJIHGFEDCBA").find((d) => !taken.has(d)) || ""
  );
});

function blankServer(firstDrive: string): ServerDraft {
  return {
    id: "",
    name: "",
    baseUrl: "",
    username: "",
    remember: true,
    mounts: [
      {
        name: "",
        path: "/",
        drive: firstDrive,
        auto: false,
      },
    ],
  };
}

const pageTitle = computed(() =>
  page.value === "drives"
    ? "我的驱动器"
    : page.value === "logs"
      ? "活动日志"
      : "设置",
);

const pageSubtitle = computed(() => {
  if (page.value === "drives" && servers.value.length > 0) {
    if (language.value === "en") return servers.value.length + (servers.value.length === 1 ? " server" : " servers") + " · " + onlineCount.value + "/" + allMounts.value.length + " connected";
    return `${servers.value.length} 台服务器 · ${onlineCount.value}/${allMounts.value.length} 个盘符已连接`;
  }
  return "";
});

const startupNotice = computed<StartupNotice | null>(() => {
  const s = diag.value?.startup;
  if (!s) return null;
  if (s.readError) return { text: s.readError, action: "" };
  if (settings.value.autostart && !s.registered) {
    return {
      text: "设置已开启开机自启，但 Windows 启动项未注册。",
      action: "修复启动项",
    };
  }
  if (!settings.value.autostart && s.registered) {
    return {
      text: "检测到残留的 Windows 启动项（设置当前为关闭）。",
      action: "清理启动项",
    };
  }
  if (settings.value.autostart && s.registered && !s.pathMatches) {
    return {
      text: "当前注册的启动路径与运行位置不一致，可点击右侧同步路径。",
      action: "同步路径",
    };
  }
  if (
    settings.value.autostart &&
    s.registered &&
    s.pathMatches &&
    s.minimized !== settings.value.startMinimized
  ) {
    return {
      text: "当前开机启动参数与「静默驻留托盘」设置不一致，可点击右侧同步启动项。",
      action: "同步启动项",
    };
  }
  return null;
});

function applySettings(next?: Partial<AppSettings>, version?: number, systemLanguage?: Language) {
  if (!next) return;
  if (typeof version === "number") {
    if (version < settingsVersion.value) return;
    settingsVersion.value = version;
  }
  settings.value = { ...defaultSettings(), ...next };
  setLanguage(next.language ?? initialLanguage, systemLanguage);
  settingsSynced.value = true;
}

let timer = 0;
let timeout = 0;
function tell(msg: string, kind: "ok" | "error" = "ok") {
  clearTimeout(timeout);
  toastKind.value = kind;
  toast.value = msg;
  timeout = window.setTimeout(() => (toast.value = ""), 4000);
}

const call = (op: string, data: object = {}) =>
  invoke<any>("request", { payload: { op, ...data } });

let refreshing: Promise<void> | undefined;
let refreshQueued = false;
let manualQueued = false;

function refresh(manual = false): Promise<void> {
  refreshQueued = true;
  manualQueued ||= manual;
  return (refreshing ??= drainRefreshes());
}

async function drainRefreshes() {
  try {
    while (refreshQueued) {
      const manual = manualQueued;
      refreshQueued = manualQueued = false;
      await refreshOnce(manual);
    }
  } finally {
    refreshing = undefined;
  }
}

async function refreshOnce(manual: boolean) {
  try {
    const v = await call("list", { logs: page.value === "logs" });
    if (refreshQueued) {
      // A save or navigation may have invalidated this snapshot.
      manualQueued ||= manual;
      return;
    }
    servers.value = v.servers || [];
    used.value = v.used || 0;
    logs.value = v.logs || [];
    applySettings(v.settings, v.settingsVersion, v.systemLanguage);
    const migrateLanguage = !ready.value && v.settings && !v.settings.language && initialLanguage !== "system";
    ready.value = true;
    fault.value = "";
    if (migrateLanguage) await updateSetting({ language: initialLanguage }, true);
    if (page.value === "settings") {
      const ok = await loadDiagnostics(manual);
      if (manual && ok) tell("已刷新系统状态");
    } else if (manual) {
      tell("已刷新盘符状态");
    }
  } catch (e) {
    if (!refreshQueued) fault.value = String(e);
  }
}

async function loadDiagnostics(refreshCache = false): Promise<boolean> {
  try {
    const d = await call("diagnostics", { refreshCache });
    diag.value = d;
    diagStale.value = false;
    applySettings(d.settings, d.settingsVersion, d.systemLanguage);
    return true;
  } catch (e) {
    diagStale.value = true;
    tell(String(e), "error");
    return false;
  }
}

async function switchPage(next: PageId) {
  menu.value = "";
  page.value = next;
  if (next === "logs") {
    await refresh();
  } else if (next === "settings") {
    await loadDiagnostics();
  }
}

onMounted(() => {
  refresh();
  timer = window.setInterval(() => {
    if (
      !document.hidden &&
      !drawerOpen.value &&
      !confirmOpen.value &&
      !pending.value &&
      page.value !== "settings" &&
      !refreshing
    ) {
      refresh();
    }
  }, 2500);
});

onUnmounted(() => {
  clearInterval(timer);
  clearTimeout(timeout);
});

function openServerEditor(s?: ServerGroup) {
  menu.value = "";
  dialogSession += 1;
  invalidateBrowse();
  allowInsecureHttp.value = false;
  confirmOpen.value = false;
  confirmMode.value = "";
  targetServerId.value = s?.id || "";
  targetDrive.value = "";
  targetLabel.value = s?.name || "";
  note.value = "";
  bad.value = false;
  password.value = "";
  passwordVisible.value = false;
  browserOpen.value = false;
  browserPath.value = "/";
  browserJump.value = "/";
  if (s) {
    draftServer.value = {
      id: s.id,
      name: s.name,
      baseUrl: s.baseUrl,
      username: s.username,
      remember: s.remember,
      mounts: s.mounts.map((m) => ({
        name: m.name,
        path: m.path,
        drive: m.drive,
        auto: m.auto,
        locked: m.status === "online" || m.status === "stale",
      })),
    };
  } else {
    const taken = externalUsedDrives("");
    const first =
      Array.from("ZYXWVUTSRQPONMLKJIHGFEDCBA").find((d) => !taken.has(d)) || "";
    draftServer.value = blankServer(first);
  }
  drawerOpen.value = true;
}

function closeDrawer() {
  if (pending.value) return;
  dialogSession += 1;
  invalidateBrowse();
  allowInsecureHttp.value = false;
  password.value = "";
  browserOpen.value = false;
  drawerOpen.value = false;
}

function openConfirmDialog(
  kind: Exclude<ConfirmMode, "">,
  opts: { serverId?: string; drive?: string; label: string },
) {
  menu.value = "";
  drawerOpen.value = false;
  confirmMode.value = kind;
  targetServerId.value = opts.serverId || "";
  targetDrive.value = opts.drive || "";
  targetLabel.value = opts.label;
  note.value = "";
  bad.value = false;
  password.value = "";
  passwordVisible.value = false;
  confirmOpen.value = true;
}

function closeConfirm() {
  if (pending.value) return;
  password.value = "";
  confirmMode.value = "";
  confirmOpen.value = false;
}

function addMountRow(path = "/", name = "") {
  const drive = nextFreeDrive.value;
  if (!drive) {
    bad.value = true;
    note.value = "没有剩余可用盘符";
    return;
  }
  draftServer.value.mounts.push({
    name,
    path,
    drive,
    auto: false,
    locked: false,
  });
}

function removeMountRow(index: number) {
  if (
    draftServer.value.mounts.length <= 1 ||
    draftServer.value.mounts[index]?.locked
  ) {
    return;
  }
  draftServer.value.mounts.splice(index, 1);
}

function onRememberChanged() {
  if (!draftServer.value.remember) {
    draftServer.value.mounts.forEach((m) => (m.auto = false));
  }
}

function normalizePathDisplay(p: string): string {
  const clean = p
    .trim()
    .replace(/\\/g, "/")
    .replace(/\/+/g, "/")
    .replace(/\/+$/, "");
  if (!clean) return "/";
  return clean.startsWith("/") ? clean : `/${clean}`;
}

function isFolderMapped(path: string): boolean {
  const key = normalizePathDisplay(path);
  return draftServer.value.mounts.some((m) => normalizePathDisplay(m.path) === key);
}

function toggleBrowseFolder(folder: FolderItem) {
  const key = normalizePathDisplay(folder.path);
  const existingIdx = draftServer.value.mounts.findIndex(
    (m) => normalizePathDisplay(m.path) === key,
  );
  if (existingIdx >= 0) {
    const existing = draftServer.value.mounts[existingIdx];
    if (existing.locked) {
      bad.value = true;
      note.value = language.value === "en" ? "Disconnect " + existing.drive + ": before removing it." : `盘符 ${existing.drive}: 处于已连接状态，无法在此移除`;
      return;
    }
    if (draftServer.value.mounts.length <= 1) {
      draftServer.value.mounts[0] = {
        ...existing,
        name: "",
        path: "/",
      };
      return;
    }
    draftServer.value.mounts.splice(existingIdx, 1);
    return;
  }
  if (
    draftServer.value.mounts.length === 1 &&
    !draftServer.value.mounts[0].locked &&
    !draftServer.value.mounts[0].name.trim() &&
    draftServer.value.mounts[0].path === "/"
  ) {
    draftServer.value.mounts[0].name = folder.name;
    draftServer.value.mounts[0].path = folder.path;
    return;
  }
  addMountRow(folder.path, folder.name);
}

function parentPath(p: string): string {
  const parts = p.split("/").filter(Boolean);
  parts.pop();
  return parts.length ? `/${parts.join("/")}` : "/";
}

const browseQuickPaths = computed(() => {
  const seen = new Set<string>(["/"]);
  const out: string[] = ["/"];
  for (const m of draftServer.value.mounts) {
    // Preserve real directory case for case-sensitive WebDAV servers (R2-M04).
    const display = normalizePathDisplay(m.path);
    if (display !== "/") {
      const parent = parentPath(display);
      if (parent !== "/" && !seen.has(parent)) {
        seen.add(parent);
        out.push(parent);
      }
    }
  }
  return out.slice(0, 4);
});

async function browse(path = "/") {
  const reqBase = normalizeUrlCompare(draftServer.value.baseUrl);
  const reqUser = draftServer.value.username.trim();
  if (!reqBase) {
    browserError.value = "请先填写 WebDAV 根地址";
    browserOpen.value = true;
    return;
  }
  const reqSeq = ++browseSeq;
  const reqSession = dialogSession;
  browserOpen.value = true;
  browserLoading.value = true;
  browserError.value = "";
  try {
    const res = await call("browse", {
      serverId: targetServerId.value,
      baseUrl: draftServer.value.baseUrl.trim(),
      path: path.trim() || "/",
      username: reqUser,
      password: password.value,
      allowInsecureHttp: allowInsecureHttp.value,
    });
    // Drop stale response if drawer closed/reopened or server URL/username changed (M-07).
    if (
      reqSeq !== browseSeq ||
      reqSession !== dialogSession ||
      normalizeUrlCompare(draftServer.value.baseUrl) !== reqBase ||
      draftServer.value.username.trim() !== reqUser
    ) {
      return;
    }
    browserPath.value = res.path || "/";
    browserJump.value = browserPath.value;
    browserFolders.value = res.folders || [];
    browserTruncated.value = !!res.truncated;
  } catch (e) {
    if (reqSeq !== browseSeq || reqSession !== dialogSession) return;
    browserError.value = String(e);
  } finally {
    if (reqSeq === browseSeq && reqSession === dialogSession) {
      browserLoading.value = false;
    }
  }
}

async function act(
  op: string,
  drive = "",
  data: object = {},
  fromSurface: "none" | "drawer" | "confirm" = "none",
) {
  if (pending.value) return;
  pending.value = true;
  note.value = "";
  bad.value = false;
  try {
    const reply = await call(op, { drive, ...data });
    if (op === "probe") {
      note.value = reply.message;
      return;
    }
    if (fromSurface === "drawer" && drawerOpen.value) {
      dialogSession += 1;
      invalidateBrowse();
      allowInsecureHttp.value = false;
      password.value = "";
      browserOpen.value = false;
      drawerOpen.value = false;
    }
    if (fromSurface === "confirm" && confirmOpen.value) {
      password.value = "";
      confirmMode.value = "";
      confirmOpen.value = false;
    }
    if (reply.message) tell(reply.message);
    if (op === "save_server") {
      query.value = "";
      filter.value = "全部";
    }
    if (op === "sync_startup") {
      await loadDiagnostics();
      return;
    }
    await refresh();
  } catch (e) {
    if (
      (fromSurface === "drawer" && drawerOpen.value) ||
      (fromSurface === "confirm" && confirmOpen.value)
    ) {
      bad.value = true;
      note.value = String(e);
    } else {
      tell(String(e), "error");
    }
  } finally {
    pending.value = false;
  }
}

async function forceSyncSettings(): Promise<boolean> {
  try {
    const v = await call("list", { logs: false });
    servers.value = v.servers || [];
    used.value = v.used || 0;
    applySettings(v.settings, v.settingsVersion, v.systemLanguage);
    if (page.value === "settings") {
      await loadDiagnostics();
    }
    return true;
  } catch {
    settingsSynced.value = false;
    return false;
  }
}

async function updateSetting(patch: Partial<AppSettings>, migrating = false) {
  if (pending.value || !ready.value || !settingsSynced.value) return;
  pending.value = true;
  const previous = { ...settings.value };
  const expectedSettingsVersion = settingsVersion.value;
  const next = { ...settings.value, ...patch };
  settings.value = next;
  try {
    const reply = await call("save_settings", {
      settings: next,
      expectedSettingsVersion,
    });
    if (reply.settings) {
      applySettings(reply.settings, reply.settingsVersion, reply.systemLanguage);
    } else if (typeof reply.settingsVersion === "number") {
      settingsVersion.value = Math.max(
        settingsVersion.value,
        reply.settingsVersion,
      );
    }
    if (reply.message && !migrating) tell(reply.message);
    if (page.value === "settings" && !migrating) {
      await loadDiagnostics();
    }
  } catch (e) {
    if (settingsVersion.value === expectedSettingsVersion) {
      settings.value = previous;
    }
    tell(String(e), "error");
    await forceSyncSettings();
  } finally {
    pending.value = false;
  }
}

async function toggleDriveAuto(s: ServerGroup, r: MountRow) {
  if (pending.value || r.status === "busy") return;
  if (!s.remember) {
    tell("自动连接需先在「编辑服务器」中勾选记住密码", "error");
    return;
  }
  await act("toggle_auto", r.drive, { enabled: !r.auto });
}

async function startWebClient() {
  if (pending.value) return;
  pending.value = true;
  try {
    const reply = await call("start_webclient");
    if (reply.webclient && diag.value) {
      diag.value = { ...diag.value, webclient: reply.webclient };
    }
    if (reply.message) tell(reply.message);
  } catch (e) {
    tell(String(e), "error");
    await loadDiagnostics();
  } finally {
    pending.value = false;
  }
}

async function scheduleCacheClear() {
  if (pending.value) return;
  pending.value = true;
  try {
    const reply = await call("schedule_cache_clear");
    if (diag.value) {
      diag.value = {
        ...diag.value,
        pendingCacheClear: !!reply.pendingCacheClear,
      };
    }
    if (reply.message) tell(reply.message);
  } catch (e) {
    tell(String(e), "error");
  } finally {
    pending.value = false;
  }
}

function submitServer() {
  invalidateBrowse();
  const payload = {
    id: targetServerId.value,
    name: draftServer.value.name.trim(),
    baseUrl: draftServer.value.baseUrl.trim(),
    username: draftServer.value.username.trim(),
    remember: draftServer.value.remember,
    mounts: draftServer.value.mounts.map((m) => ({
      name: m.name.trim(),
      path: m.path.trim() || "/",
      drive: m.drive,
      auto: draftServer.value.remember ? m.auto : false,
    })),
  };
  act(
    "save_server",
    "",
    {
      serverId: targetServerId.value,
      server: payload,
      // Never persist a temporary browse-only password when remember=false (L-02)
      // or send password changes while mounts are locked online (H-04).
      password:
        draftServer.value.remember && !hasLockedMounts.value
          ? password.value
          : "",
    },
    "drawer",
  );
}

function submitConfirm() {
  if (!confirmMode.value) return;
  if (confirmMode.value === "delete_server") {
    act("delete_server", "", { serverId: targetServerId.value }, "confirm");
  } else if (confirmMode.value === "delete_mount") {
    act("delete_mount", targetDrive.value, {}, "confirm");
  } else if (confirmMode.value === "connect_server") {
    act(
      "connect_server",
      "",
      { serverId: targetServerId.value, password: password.value },
      "confirm",
    );
  } else {
    act(
      confirmMode.value,
      targetDrive.value,
      { password: password.value },
      "confirm",
    );
  }
}

function connectMount(s: ServerGroup, r: MountRow) {
  if (!s.remember) {
    openConfirmDialog("connect", {
      drive: r.drive,
      label: `${r.name} (${r.drive}:)`,
    });
  } else {
    act("connect", r.drive);
  }
}

function connectServer(s: ServerGroup) {
  if (!s.remember) {
    openConfirmDialog("connect_server", {
      serverId: s.id,
      label: language.value === "en" ? s.name + " (all drives)" : `${s.name}（全部 ${s.mounts.length} 个盘符）`,
    });
  } else {
    act("connect_server", "", { serverId: s.id });
  }
}
</script>

<template>
  <div class="app-frame" @click="menu = ''" @keydown.esc="menu = ''">
    <Sidebar
      :page="page"
      :ready="ready"
      :fault="fault"
      :online-count="onlineCount"
      :total-count="allMounts.length"
      :version="diag?.version || version"
      :theme-mode="themeMode"
      @navigate="switchPage"
      @cycle-theme="cycleThemeMode"
    />

    <div class="workspace-col">
      <TitleBar />

      <main class="workspace-main">
        <div class="workspace-inner">
          <header class="page-head">
            <div class="page-title-group">
              <h1>{{ t(pageTitle) }}</h1>
              <span v-if="pageSubtitle" class="page-sub">{{ pageSubtitle }}</span>
            </div>
            <div class="page-tools">
              <button
                v-if="page === 'logs'"
                type="button"
                class="btn secondary sm"
                :disabled="pending || !logs.length"
                @click="act('clear_logs')"
              >
                <Eraser :size="14" />{{ t("清空日志") }}
              </button>
              <button
                type="button"
                class="icon-btn bordered"
                :aria-label="t('刷新状态')"
                :title="t('刷新状态')"
                @click="refresh(true)"
              >
                <RefreshCw :size="15" />
              </button>
              <button
                v-if="page === 'drives'"
                type="button"
                class="btn primary"
                :disabled="!ready || !!fault || pending"
                @click="openServerEditor()"
              >
                <Plus :size="15" />{{ t("添加服务器") }}
              </button>
            </div>
          </header>

          <div v-if="fault" class="alert-banner error">{{ t(fault) }}</div>

          <LogsView
            v-else-if="page === 'logs'"
            :logs="logs"
            :log-limit="settings.logLimit"
          />

          <SettingsView
            v-else-if="page === 'settings'"
            :settings="settings"
            :diag="diag"
            :diag-stale="diagStale"
            :ready="ready"
            :settings-synced="settingsSynced"
            :pending="pending"
            :startup-notice="startupNotice"
            :theme-mode="themeMode"
            @update-setting="updateSetting"
            @sync-startup="act('sync_startup')"
            @start-webclient="startWebClient"
            @open-data-dir="act('open_data_dir')"
            @schedule-cache-clear="scheduleCacheClear"
            @open-project-url="act('open_project_url')"
            @set-theme="setThemeMode"
          />

          <DrivesView
            v-else-if="ready"
            :servers="servers"
            :filtered-servers="filteredServers"
            :all-mounts-count="allMounts.length"
            :auto-enabled-count="autoEnabledCount"
            :has-recoverable-auto="hasRecoverableAuto"
            :filters="filters"
            :filter="filter"
            :query="query"
            :settings="settings"
            :ready="ready"
            :settings-synced="settingsSynced"
            :pending="pending"
            :menu="menu"
            @update:filter="filter = $event"
            @update:query="query = $event"
            @update:menu="menu = $event"
            @open-server-editor="openServerEditor"
            @connect-server="connectServer"
            @disconnect-server="
              act('disconnect_server', '', { serverId: $event.id })
            "
            @delete-server="
              openConfirmDialog('delete_server', {
                serverId: $event.id,
                label: $event.name,
              })
            "
            @connect-mount="connectMount"
            @disconnect-mount="act('disconnect', $event)"
            @open-mount="act('open', $event)"
            @cleanup-mount="
              openConfirmDialog('cleanup', {
                drive: $event.drive,
                label: `${$event.name} (${$event.drive}:)`,
              })
            "
            @delete-mount="
              openConfirmDialog('delete_mount', {
                drive: $event.drive,
                label: `${$event.name} (${$event.drive}:)`,
              })
            "
            @toggle-auto="toggleDriveAuto"
            @toggle-global-auto="
              updateSetting({ autoReconnect: !settings.autoReconnect })
            "
            @resume-auto="act('resume_auto')"
            @go-settings="switchPage('settings')"
          />
        </div>
      </main>
    </div>

    <ServerDrawer
      :open="drawerOpen"
      :is-edit="!!targetServerId"
      :draft-server="draftServer"
      :password="password"
      :password-visible="passwordVisible"
      :allow-insecure-http="allowInsecureHttp"
      :has-locked-mounts="hasLockedMounts"
      :reuse-password="reusePassword"
      :pending="pending"
      :note="note"
      :bad="bad"
      :settings-autostart="settings.autostart"
      :next-free-drive="nextFreeDrive"
      :available-drives-for-row="availableDrivesForRow"
      :browser-open="browserOpen"
      :browser-path="browserPath"
      :browser-jump="browserJump"
      :browser-folders="browserFolders"
      :browser-truncated="browserTruncated"
      :browser-loading="browserLoading"
      :browser-error="browserError"
      :browse-quick-paths="browseQuickPaths"
      :is-folder-mapped="isFolderMapped"
      @close="closeDrawer"
      @submit="submitServer"
      @probe="act('probe', '', { baseUrl: draftServer.baseUrl }, 'drawer')"
      @browse="browse"
      @close-browser="browserOpen = false"
      @update:browser-jump="browserJump = $event"
      @update:password="password = $event"
      @update:password-visible="passwordVisible = $event"
      @update:allow-insecure-http="allowInsecureHttp = $event"
      @toggle-browse-folder="toggleBrowseFolder"
      @add-mount-row="addMountRow('/', '')"
      @remove-mount-row="removeMountRow"
      @remember-changed="onRememberChanged"
    />

    <ConfirmDialog
      :open="confirmOpen"
      :mode="confirmMode"
      :target-label="targetLabel"
      :password="password"
      :password-visible="passwordVisible"
      :pending="pending"
      :note="note"
      :bad="bad"
      @close="closeConfirm"
      @submit="submitConfirm"
      @update:password="password = $event"
      @update:password-visible="passwordVisible = $event"
    />

    <div v-if="toast" class="toast" :class="toastKind" role="status">
      <AlertCircle v-if="toastKind === 'error'" :size="15" />
      <CheckCircle2 v-else :size="15" />
      <span>{{ t(toast) }}</span>
    </div>
  </div>
</template>
