export type PageId = "drives" | "logs" | "settings";

export type ThemeMode = "system" | "light" | "dark";

export type SelectOption<T extends string | number = string | number> = {
  value: T;
  label: string;
  hint?: string;
};

export type MountDraft = {
  name: string;
  path: string;
  drive: string;
  auto: boolean;
  locked?: boolean;
};

export type MountRow = {
  name: string;
  path: string;
  drive: string;
  auto: boolean;
  address: string;
  status: string;
  paused: boolean;
  error?: string | null;
};

export type ServerGroup = {
  id: string;
  name: string;
  baseUrl: string;
  username: string;
  remember: boolean;
  mounts: MountRow[];
};

export type ServerDraft = {
  id: string;
  name: string;
  baseUrl: string;
  username: string;
  remember: boolean;
  mounts: MountDraft[];
};

export type FolderItem = {
  name: string;
  path: string;
};

export type LogEntry = { time: number } & (
  | { event?: undefined; message: string }
  | {
      event: "connected" | "disconnected" | "connectFailed" | "disconnectFailed";
      drive: string;
      name: string;
      error?: string | null;
    }
);

export type LanguageMode = "system" | "en" | "zh-CN";

export type AppSettings = {
  language?: LanguageMode;
  autostart: boolean;
  startMinimized: boolean;
  autoReconnect: boolean;
  checkIntervalSecs: number;
  retryBaseSecs: number;
  maxRetries: number;
  logLimit: number;
};

export type Diagnostics = {
  webclient: {
    state: string;
    startType: string;
    detail: string;
  };
  startup: {
    registered: boolean;
    pathMatches: boolean;
    minimized: boolean;
    command: string;
    readError?: string | null;
  };
  dataDir: string;
  cacheDir: string;
  cacheBytes: number;
  cacheClearable?: boolean;
  cacheTruncated?: boolean;
  cacheReason?: string;
  pendingCacheClear: boolean;
  settingsVersion?: number;
  version: string;
  projectUrl?: string;
};

export type ConfirmMode =
  | ""
  | "delete_server"
  | "delete_mount"
  | "cleanup"
  | "connect"
  | "connect_server";

export type StartupNotice = {
  text: string;
  action: string;
};

export const PROJECT_URL = "https://github.com/Lovest20018/webdav-drive";

export const STATUS_LABELS: Record<string, string> = {
  busy: "处理中",
  offline: "未连接",
  online: "已连接",
  occupied: "盘符占用",
  stale: "已断线",
  unknown: "状态未知",
};

export const WEBCLIENT_LABELS: Record<string, string> = {
  running: "运行中",
  stopped: "未运行",
  starting: "启动中",
  stopping: "停止中",
  disabled: "已禁用",
  missing: "未安装",
  unknown: "未知",
};

export function defaultSettings(): AppSettings {
  return {
    autostart: false,
    startMinimized: true,
    autoReconnect: true,
    checkIntervalSecs: 60,
    retryBaseSecs: 5,
    maxRetries: 5,
    logLimit: 120,
  };
}

export function isMountTrouble(r: MountRow): boolean {
  return !!r.error || ["unknown", "occupied", "stale"].includes(r.status);
}
