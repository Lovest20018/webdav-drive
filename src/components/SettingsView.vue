<script setup lang="ts">
import { version, license } from "../../package.json";
import { t, language } from "../composables/useI18n";
import { computed } from "vue";
import {
  FolderOpen,
  Eraser,
  Wrench,
  ArrowUpRight,
  ShieldCheck,
  Monitor,
  Sun,
  Moon,
} from "@lucide/vue";
import Logo from "../Logo.vue";
import FluentSelect from "./FluentSelect.vue";
import {
  PROJECT_URL,
  WEBCLIENT_LABELS,
  type AppSettings,
  type Diagnostics,
  type SelectOption,
  type StartupNotice,
  type ThemeMode,
} from "../types";

const props = defineProps<{
  settings: AppSettings;
  diag: Diagnostics | null;
  diagStale: boolean;
  ready: boolean;
  settingsSynced: boolean;
  pending: boolean;
  startupNotice: StartupNotice | null;
  themeMode: ThemeMode;
}>();

const emit = defineEmits<{
  (e: "update-setting", patch: Partial<AppSettings>): void;
  (e: "sync-startup"): void;
  (e: "start-webclient"): void;
  (e: "open-data-dir"): void;
  (e: "schedule-cache-clear"): void;
  (e: "open-project-url"): void;
  (e: "set-theme", mode: ThemeMode): void;
}>();

function withCustomOption(
  presets: Array<SelectOption<number>>,
  current: number,
  unit: string,
): Array<SelectOption<number>> {
  if (presets.some((o) => o.value === current)) return presets;
  return [
    ...presets,
    { value: current, label: language.value === "en" ? current + " " + t(unit) + " (custom)" : `${current} ${unit}（自定义）` },
  ].sort((a, b) => a.value - b.value);
}

const intervalOptions = computed(() =>
  withCustomOption(
    [
      { value: 30, label: t("30 秒") },
      { value: 60, label: t("1 分钟（推荐）") },
      { value: 120, label: t("2 分钟") },
      { value: 300, label: t("5 分钟") },
    ],
    props.settings.checkIntervalSecs,
    "秒",
  ),
);

const retryBaseOptions = computed(() =>
  withCustomOption(
    [
      { value: 5, label: t("5 秒（推荐）") },
      { value: 10, label: t("10 秒") },
      { value: 15, label: t("15 秒") },
      { value: 30, label: t("30 秒") },
    ],
    props.settings.retryBaseSecs,
    "秒",
  ),
);

const maxRetryOptions = computed(() =>
  withCustomOption(
    [
      { value: 0, label: t("不自动重试") },
      { value: 3, label: t("3 次") },
      { value: 5, label: t("5 次（推荐）") },
      { value: 8, label: t("8 次") },
    ],
    props.settings.maxRetries,
    "次",
  ),
);

const logLimitOptions = computed(() =>
  withCustomOption(
    [
      { value: 120, label: t("120 条（默认）") },
      { value: 300, label: t("300 条") },
      { value: 500, label: t("500 条") },
    ],
    props.settings.logLimit,
    "条",
  ),
);

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 MB";
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
</script>

<template>
  <div class="settings-view">
    <div v-if="!settingsSynced" class="alert-banner error">
      {{ t("设置状态未能与后台同步，请点击右上角刷新按钮确认最新配置后再修改。") }}
    </div>
    <div v-else-if="diagStale" class="alert-banner warn">
      {{ t("系统诊断刷新失败，下方可能显示上次缓存状态。") }}
    </div>

    <div class="settings-stack">
      <!-- Appearance -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("外观与主题") }}</h3>
          <small>{{ t("适配 Windows 11 浅色与深色模式，切换即时生效") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("界面主题") }}</strong>
            <small>{{ t("默认跟随 Windows 系统外观自动切换。") }}</small>
          </div>
          <div class="setting-ctrl">
            <div class="segmented" role="radiogroup" :aria-label="t('界面主题')">
              <button
                type="button"
                role="radio"
                :aria-checked="themeMode === 'system'"
                :class="{ active: themeMode === 'system' }"
                @click="emit('set-theme', 'system')"
              >
                <Monitor :size="14" />{{ t("跟随系统") }}
              </button>
              <button
                type="button"
                role="radio"
                :aria-checked="themeMode === 'light'"
                :class="{ active: themeMode === 'light' }"
                @click="emit('set-theme', 'light')"
              >
                <Sun :size="14" />{{ t("浅色") }}
              </button>
              <button
                type="button"
                role="radio"
                :aria-checked="themeMode === 'dark'"
                :class="{ active: themeMode === 'dark' }"
                @click="emit('set-theme', 'dark')"
              >
                <Moon :size="14" />{{ t("深色") }}
              </button>
            </div>
          </div>
        </div>
      </section>

      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("语言") }}</h3>
          <small>{{ t("管理窗口和托盘菜单使用同一种语言") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("显示语言") }}</strong>
            <small>{{ t("切换后立即生效。") }}</small>
          </div>
          <div class="setting-ctrl">
            <div class="segmented" role="radiogroup" :aria-label="t('语言')">
              <button
                v-for="mode in (['system', 'en', 'zh-CN'] as const)"
                :key="mode"
                :data-language="mode"
                type="button"
                role="radio"
                :lang="mode === 'system' ? language : mode"
                :disabled="pending || !ready || !settingsSynced"
                :aria-checked="(settings.language ?? 'system') === mode"
                :class="{ active: (settings.language ?? 'system') === mode }"
                @click="emit('update-setting', { language: mode })"
              >{{ mode === 'system' ? t("跟随系统") : mode === 'en' ? "English" : "简体中文" }}</button>
            </div>
          </div>
        </div>
      </section>

      <!-- Startup & Tray -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("启动与托盘") }}</h3>
          <small>{{ t("控制应用随 Windows 登录自动启动的行为") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("随 Windows 登录自动启动") }}</strong>
            <small>
              {{ t("注册当前用户启动项，开机后后台自动运行并按规则连接驱动器。") }}
            </small>
            <small v-if="startupNotice" class="text-warn">
              {{ t(startupNotice.text) }}
            </small>
          </div>
          <div class="setting-ctrl">
            <button
              v-if="startupNotice?.action"
              type="button"
              class="btn secondary sm"
              :disabled="pending || !ready || !settingsSynced"
              @click="emit('sync-startup')"
            >
              {{ t(startupNotice.action) }}
            </button>
            <button
              type="button"
              role="switch"
              class="switch"
              :aria-label="t('随 Windows 登录自动启动')"
              :aria-checked="settings.autostart"
              :disabled="pending || !ready || !settingsSynced"
              @click="emit('update-setting', { autostart: !settings.autostart })"
            >
              <span></span>
            </button>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("开机启动时静默驻留托盘") }}</strong>
            <small>
              {{ t("开启后随系统登录时仅在系统托盘静默运行，不自动弹出管理窗口。") }}
            </small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              role="switch"
              class="switch"
              :aria-label="t('开机启动时静默驻留托盘')"
              :aria-checked="settings.startMinimized"
              :disabled="
                pending || !ready || !settingsSynced || !settings.autostart
              "
              @click="
                emit('update-setting', {
                  startMinimized: !settings.startMinimized,
                })
              "
            >
              <span></span>
            </button>
          </div>
        </div>
      </section>

      <!-- Auto-reconnect -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("自动连接与断线恢复") }}</h3>
          <small>{{ t("统一管理后台状态巡检及网络波动后的指数退避重连") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("启用全局自动连接与断线恢复") }}</strong>
            <small>
              {{ t("关闭后，所有驱动器均暂停后台自动挂载和断线重试，仅保留手动连接。") }}
            </small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              role="switch"
              class="switch"
              :aria-label="t('启用全局自动连接与断线恢复')"
              :aria-checked="settings.autoReconnect"
              :disabled="pending || !ready || !settingsSynced"
              @click="
                emit('update-setting', {
                  autoReconnect: !settings.autoReconnect,
                })
              "
            >
              <span></span>
            </button>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("映射状态巡检间隔") }}</strong>
            <small>{{ t("有自动连接驱动器时，后台定期核对 Windows 盘符状态。") }}</small>
          </div>
          <div class="setting-ctrl">
            <FluentSelect
              :aria-label="t('映射状态巡检间隔')"
              :model-value="settings.checkIntervalSecs"
              :options="intervalOptions"
              :disabled="
                pending || !ready || !settingsSynced || !settings.autoReconnect
              "
              @update:model-value="
                emit('update-setting', { checkIntervalSecs: Number($event) })
              "
            />
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("断线重试基础间隔") }}</strong>
            <small>{{ t("临时网络故障按 3 倍指数退避重试，单次等待最长 10 分钟。") }}</small>
          </div>
          <div class="setting-ctrl">
            <FluentSelect
              :aria-label="t('断线重试基础间隔')"
              :model-value="settings.retryBaseSecs"
              :options="retryBaseOptions"
              :disabled="
                pending ||
                !ready ||
                !settingsSynced ||
                !settings.autoReconnect ||
                settings.maxRetries === 0
              "
              @update:model-value="
                emit('update-setting', { retryBaseSecs: Number($event) })
              "
            />
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("单次断线最大重试次数") }}</strong>
            <small>{{ t("达到上限后暂停重试，直到网络变化、系统唤醒或手动恢复。") }}</small>
          </div>
          <div class="setting-ctrl">
            <FluentSelect
              :aria-label="t('单次断线最大重试次数')"
              :model-value="settings.maxRetries"
              :options="maxRetryOptions"
              :disabled="
                pending || !ready || !settingsSynced || !settings.autoReconnect
              "
              @update:model-value="
                emit('update-setting', { maxRetries: Number($event) })
              "
            />
          </div>
        </div>
      </section>

      <!-- System service & logs -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("系统服务与日志") }}</h3>
          <small>{{ t("检查 Windows WebClient 服务状态及活动日志保留策略") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <div class="inline-title">
              <strong>{{ t("Windows WebClient 服务") }}</strong>
              <span
                v-if="diag"
                class="status-pill"
                :class="
                  diag.webclient.state === 'running'
                    ? 'online'
                    : diag.webclient.state === 'disabled' ||
                        diag.webclient.state === 'missing'
                      ? 'issue'
                      : 'offline'
                "
              >
                <i></i>
                {{
                  t(WEBCLIENT_LABELS[diag.webclient.state] || diag.webclient.state)
                }}
              </span>
            </div>
            <small>{{
              (diag?.webclient.detail && t(diag.webclient.detail)) || t("正在检测系统服务状态…")
            }}</small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              class="btn secondary sm"
              :disabled="pending || diag?.webclient.state === 'missing'"
              @click="emit('start-webclient')"
            >
              <Wrench :size="14" />
              {{ diag?.webclient.state === "running" ? t("重新检查") : t("尝试启动") }}
            </button>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("活动日志保留条数") }}</strong>
            <small>{{ t("仅保留在当前后台进程内存中，退出后台后自动清空。") }}</small>
          </div>
          <div class="setting-ctrl">
            <FluentSelect
              :aria-label="t('活动日志保留条数')"
              :model-value="settings.logLimit"
              :options="logLimitOptions"
              :disabled="pending || !ready || !settingsSynced"
              @update:model-value="
                emit('update-setting', { logLimit: Number($event) })
              "
            />
          </div>
        </div>
      </section>

      <!-- Data & Cache -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("数据与缓存") }}</h3>
          <small>{{ t("独立管理 3.x 配置目录与 WebView2 磁盘缓存") }}</small>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("配置与数据目录") }}</strong>
            <small class="mono path-line">{{ diag?.dataDir || t("加载中…") }}</small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              class="btn secondary sm"
              :disabled="pending"
              @click="emit('open-data-dir')"
            >
              <FolderOpen :size="14" />{{ t("打开目录") }}
            </button>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("WebView2 磁盘缓存") }}</strong>
            <small v-if="diag && diag.cacheClearable === false" class="text-warn">
              {{ t(diag.cacheReason || "当前目录不支持自动清理界面缓存。") }}
            </small>
            <small v-else>
              {{ language === "en" ? "About " : "当前约 " }}{{ formatBytes(diag?.cacheBytes || 0) }}{{ diag?.cacheTruncated ? (language === "en" ? " or more" : " 以上") : "" }} · {{ t("仅清理磁盘与着色器缓存目录，关闭管理窗口后由后台安全执行，不影响驱动器映射。") }}
            </small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              class="btn secondary sm"
              :disabled="
                pending ||
                !ready ||
                diag?.pendingCacheClear ||
                diag?.cacheClearable === false
              "
              @click="emit('schedule-cache-clear')"
            >
              <Eraser :size="14" />
              {{ diag?.pendingCacheClear ? t("已安排清理") : t("清理界面缓存") }}
            </button>
          </div>
        </div>
      </section>

      <!-- About -->
      <section class="surface-card settings-section">
        <div class="section-head">
          <h3>{{ t("关于与说明") }}</h3>
          <small>{{ t("项目仓库、架构特点与使用注意事项") }}</small>
        </div>
        <div class="setting-row">
          <div class="about-brand">
            <Logo />
            <div class="setting-meta">
              <div class="inline-title">
                <strong>WebDAV Drive</strong>
                <span class="meta-chip">v{{ diag?.version || version }}</span>
                <span class="meta-chip">{{ license }}</span>
              </div>
              <small>
                {{ t("轻量级 Windows WebDAV 网络驱动器客户端，采用 Rust 原生托盘后台 + 按需启动的 Tauri 2 / Vue 3 管理界面，基于 GPL-3.0-only 协议开源。") }}
              </small>
            </div>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("GitHub 项目仓库") }}</strong>
            <small class="mono path-line">{{
              diag?.projectUrl || PROJECT_URL
            }}</small>
          </div>
          <div class="setting-ctrl">
            <button
              type="button"
              class="btn secondary sm"
              :disabled="pending"
              @click="emit('open-project-url')"
            >
              {{ t("访问 GitHub") }}<ArrowUpRight :size="14" />
            </button>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-meta">
            <strong>{{ t("使用说明") }}</strong>
            <ul class="about-notes">
              <li>
                {{ t("单台 WebDAV 服务器只需配置一次地址与账号密码，即可为多个子目录分别分配不同 Windows 盘符，并支持通过「浏览服务器目录」直接勾选映射。") }}
              </li>
              <li>
                {{ t("基于 Windows 原生 WebClient 服务与 WNet 网络盘映射，文件传输由系统直接处理；关闭窗口后界面进程完全退出，仅保留低占用后台驻留托盘。") }}
              </li>
              <li>
                {{ t("账号密码由 Windows 凭据管理器加密保存，本地配置文件仅记录服务器与映射参数，不存储明文密码；请以普通用户身份运行，确保盘符与资源管理器处于同一会话。") }}
              </li>
            </ul>
          </div>
        </div>
      </section>
    </div>

    <footer class="workspace-foot">
      <ShieldCheck :size="14" />
      <span>{{ t("密码由 Windows 凭据管理器保管，关闭窗口仅退出界面，后台继续驻留托盘") }}</span>
    </footer>
  </div>
</template>
