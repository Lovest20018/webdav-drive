<script setup lang="ts">
import { t, language } from "../composables/useI18n";
import {
  Server as ServerIcon,
  FolderOpen,
  Plus,
  Pencil,
  Trash2,
  Power,
  ShieldCheck,
  ChevronRight,
  Search,
  Ellipsis,
  RotateCw,
  ArrowUpRight,
  Play,
  Sparkles,
} from "@lucide/vue";
import Drive from "../Drive.vue";
import {
  STATUS_LABELS,
  isMountTrouble,
  type AppSettings,
  type MountRow,
  type ServerGroup,
} from "../types";

export type FilteredServerGroup = ServerGroup & { filteredMounts: MountRow[] };

defineProps<{
  servers: ServerGroup[];
  filteredServers: FilteredServerGroup[];
  allMountsCount: number;
  autoEnabledCount: number;
  hasRecoverableAuto: boolean;
  filters: Record<string, number>;
  filter: string;
  query: string;
  settings: AppSettings;
  ready: boolean;
  settingsSynced: boolean;
  pending: boolean;
  menu: string;
}>();

const emit = defineEmits<{
  (e: "update:filter", value: string): void;
  (e: "update:query", value: string): void;
  (e: "update:menu", value: string): void;
  (e: "open-server-editor", server?: ServerGroup): void;
  (e: "connect-server", server: ServerGroup): void;
  (e: "disconnect-server", server: ServerGroup): void;
  (e: "delete-server", server: ServerGroup): void;
  (e: "connect-mount", server: ServerGroup, mount: MountRow): void;
  (e: "disconnect-mount", drive: string): void;
  (e: "open-mount", drive: string): void;
  (e: "cleanup-mount", mount: MountRow): void;
  (e: "delete-mount", mount: MountRow): void;
  (e: "toggle-auto", server: ServerGroup, mount: MountRow): void;
  (e: "toggle-global-auto"): void;
  (e: "resume-auto"): void;
  (e: "go-settings"): void;
}>();

const serverHasOffline = (s: ServerGroup) =>
  s.mounts.some((m) => ["offline", "stale"].includes(m.status));
const serverHasOnline = (s: ServerGroup) =>
  s.mounts.some((m) => m.status === "online");
const serverBusy = (s: ServerGroup) =>
  s.mounts.some((m) => m.status === "busy");

function driveTileClass(r: MountRow): string {
  if (r.error || ["occupied", "stale", "unknown"].includes(r.status)) {
    return "issue";
  }
  if (r.status === "online") return "online";
  if (r.status === "busy") return "busy";
  return "offline";
}
</script>

<template>
  <div class="drives-view">
    <div v-if="!servers.length" class="welcome-state">
      <Drive />
      <h2>{{ t("连接你的第一台 WebDAV 服务器") }}</h2>
      <p>
        {{ t("一台服务器只需配置一次账号密码，") }}<br />
        {{ t("即可为多个共享文件夹分别分配独立 Windows 盘符。") }}
      </p>
      <button
        type="button"
        class="btn primary lg"
        @click="emit('open-server-editor')"
      >
        <Plus :size="16" />{{ t("添加服务器") }}
      </button>
    </div>

    <template v-else>
      <div class="toolbar-row">
        <div class="filters" role="tablist" :aria-label="t('状态筛选')">
          <button
            v-for="(n, key) in filters"
            :key="key"
            type="button"
            role="tab"
            :aria-selected="filter === key"
            :class="{ selected: filter === key }"
            @click="emit('update:filter', String(key))"
          >
            {{ t(String(key)) }} <span class="tab-count">{{ n }}</span>
          </button>
        </div>

        <div class="toolbar-right">
          <div class="auto-pill-bar" :title="t('控制所有已启用自动连接盘符的后台自动挂载与断线重试')">
            <RotateCw
              :size="13"
              class="auto-icon"
              :class="{ active: settings.autoReconnect && autoEnabledCount > 0 }"
            />
            <span class="auto-label">{{ t("自动连接") }}</span>
            <span class="auto-ratio">{{ autoEnabledCount }}/{{ allMountsCount }}</span>
            <button
              type="button"
              role="switch"
              class="switch xs"
              :aria-label="t('自动连接总开关')"
              :aria-checked="settings.autoReconnect"
              :disabled="pending || !ready || !settingsSynced"
              @click="emit('toggle-global-auto')"
            >
              <span></span>
            </button>
          </div>

          <label class="search-box">
            <Search :size="14" />
            <input
              :value="query"
              :placeholder="t('搜索服务器或盘符')"
              :aria-label="t('搜索驱动器')"
              @input="emit('update:query', ($event.target as HTMLInputElement).value)"
            />
          </label>
        </div>
      </div>

      <!-- Contextual notice strip: only visible when actionable -->
      <div
        v-if="
          (settings.autoReconnect && hasRecoverableAuto) ||
          (autoEnabledCount > 0 && !settings.autostart)
        "
        class="context-strip"
      >
        <div class="context-info">
          <Sparkles :size="14" class="context-icon" />
          <span v-if="settings.autoReconnect && hasRecoverableAuto">
            {{ t("部分自动连接盘符尚未在线或已暂停恢复") }}
          </span>
          <span v-else>
            {{ language === "en" ? "Auto-connect enabled for " + autoEnabledCount + (autoEnabledCount === 1 ? " drive" : " drives") : "已为 " + autoEnabledCount + " 个盘符开启自动连接" }}
          </span>
          <button
            v-if="autoEnabledCount > 0 && !settings.autostart"
            type="button"
            class="text-link"
            @click="emit('go-settings')"
          >
            {{ t("开机自启未开启，去设置") }}
          </button>
        </div>
        <button
          v-if="settings.autoReconnect && hasRecoverableAuto"
          type="button"
          class="btn soft sm"
          :disabled="pending"
          @click="emit('resume-auto')"
        >
          <Play :size="12" />{{ t("立即恢复") }}
        </button>
      </div>

      <div class="servers-stack">
        <section
          v-for="s in filteredServers"
          :key="s.id"
          class="surface-card server-card"
        >
          <div class="server-head">
            <div class="server-ident">
              <div class="server-avatar">
                <ServerIcon :size="15" />
              </div>
              <div class="server-meta">
                <div class="server-title-row">
                  <strong :title="s.name">{{ s.name }}</strong>
                  <span v-if="!s.remember" class="temp-badge">{{ t("每次输密") }}</span>
                </div>
                <div class="server-sub">
                  <span class="server-user">{{ s.username }}</span>
                  <span class="sep-dot">·</span>
                  <span class="mono server-url" :title="s.baseUrl">{{ s.baseUrl }}</span>
                </div>
              </div>
            </div>

            <div class="server-tools">
              <button
                v-if="s.mounts.length > 1 && serverHasOffline(s)"
                type="button"
                class="btn ghost sm"
                :disabled="pending || serverBusy(s)"
                @click="emit('connect-server', s)"
              >
                {{ t("全部连接") }}
              </button>
              <button
                v-if="s.mounts.length > 1 && serverHasOnline(s)"
                type="button"
                class="btn ghost sm"
                :disabled="pending || serverBusy(s)"
                @click="emit('disconnect-server', s)"
              >
                {{ t("全部断开") }}
              </button>
              <button
                type="button"
                class="btn secondary sm"
                :disabled="pending || serverBusy(s)"
                @click="emit('open-server-editor', s)"
              >
                <Pencil :size="12" />{{ t("管理映射") }}
              </button>
              <div class="menu-anchor">
                <button
                  type="button"
                  class="icon-btn"
                  :disabled="pending || serverBusy(s)"
                  :aria-label="language === 'en' ? 'More actions for ' + s.name : `服务器 ${s.name} 更多操作`"
                  @click.stop="
                    emit('update:menu', menu === `srv:${s.id}` ? '' : `srv:${s.id}`)
                  "
                >
                  <Ellipsis :size="16" />
                </button>
                <div class="popover-menu" v-if="menu === `srv:${s.id}`">
                  <button type="button" @click="emit('open-server-editor', s)">
                    <Pencil :size="14" />{{ t("编辑服务器与映射") }}
                  </button>
                  <button
                    type="button"
                    class="danger"
                    @click="emit('delete-server', s)"
                  >
                    <Trash2 :size="14" />{{ t("删除服务器") }}
                  </button>
                </div>
              </div>
            </div>
          </div>

          <div class="mount-items">
            <article
              v-for="r in s.filteredMounts"
              :key="r.drive"
              class="drive-row"
            >
              <div class="drive-tile" :class="driveTileClass(r)">
                <span>{{ r.drive }}:</span>
                <i v-if="r.status === 'online'" class="live-dot"></i>
              </div>

              <div class="drive-info">
                <div class="drive-headline">
                  <b class="drive-name" :title="r.name">{{ r.name }}</b>
                  <button
                    v-if="s.remember"
                    type="button"
                    class="auto-tag"
                    :class="{
                      on: r.auto && settings.autoReconnect && !r.paused,
                      paused: r.auto && (r.paused || !settings.autoReconnect),
                    }"
                    :disabled="pending || r.status === 'busy'"
                    :title="
                      r.auto
                        ? !settings.autoReconnect
                          ? t('已启用单盘自动连接，但全局总开关已关闭（点击切换）')
                          : r.paused
                            ? t('自动恢复已暂停，点击可关闭自动连接或点击上方立即恢复')
                            : t('已启用自动连接与断线恢复（点击关闭）')
                        : t('仅手动连接（点击开启自动连接）')
                    "
                    @click="emit('toggle-auto', s, r)"
                  >
                    <RotateCw v-if="r.auto" :size="10" />
                    {{
                      !r.auto
                        ? t("手动")
                        : !settings.autoReconnect
                          ? t("自动(总关)")
                          : r.paused
                            ? t("已暂停自动")
                            : t("自动连接")
                    }}
                  </button>
                </div>

                <div class="drive-sub">
                  <span class="mono drive-path" :title="r.address">{{ r.path }}</span>
                </div>

                <div v-if="r.error" class="drive-hint error" :title="t(r.error)">
                  {{ t(r.error) }}
                </div>
                <div
                  v-else-if="r.paused && r.auto && settings.autoReconnect"
                  class="drive-hint warn"
                >
                  {{ t("已暂停本次自动恢复，可点击「连接」或「立即恢复」") }}
                </div>
              </div>

              <div
                class="status-pill"
                :class="isMountTrouble(r) ? 'issue' : r.status"
              >
                <i></i>
                {{ r.error ? t("操作失败") : t(STATUS_LABELS[r.status] || r.status) }}
              </div>

              <div class="drive-actions">
                <template v-if="r.status === 'online'">
                  <button
                    type="button"
                    class="btn soft sm"
                    :disabled="pending"
                    @click="emit('open-mount', r.drive)"
                  >
                    <FolderOpen :size="14" />{{ t("打开") }}
                  </button>
                  <button
                    type="button"
                    class="icon-btn subtle"
                    :disabled="pending"
                    :title="t('断开连接')"
                    :aria-label="t('断开连接')"
                    @click="emit('disconnect-mount', r.drive)"
                  >
                    <Power :size="15" />
                  </button>
                </template>
                <template v-else>
                  <button
                    type="button"
                    class="btn secondary sm"
                    :disabled="
                      ['busy', 'occupied', 'unknown'].includes(r.status) ||
                      pending
                    "
                    @click="emit('connect-mount', s, r)"
                  >
                    {{ r.error ? t("重试") : t("连接") }}<ArrowUpRight :size="13" />
                  </button>
                  <div class="menu-anchor">
                    <button
                      type="button"
                      class="icon-btn"
                      :disabled="r.status === 'busy' || pending"
                      :aria-label="t('更多操作')"
                      @click.stop="
                        emit('update:menu', menu === r.drive ? '' : r.drive)
                      "
                    >
                      <Ellipsis :size="16" />
                    </button>
                    <div class="popover-menu" v-if="menu === r.drive">
                      <button
                        v-if="r.status === 'stale'"
                        type="button"
                        @click="emit('cleanup-mount', r)"
                      >
                        <Power :size="14" />{{ t("清理旧映射") }}
                      </button>
                      <button type="button" @click="emit('open-server-editor', s)">
                        <Pencil :size="14" />{{ t("编辑服务器与映射") }}
                      </button>
                      <button
                        type="button"
                        class="danger"
                        @click="emit('delete-mount', r)"
                      >
                        <Trash2 :size="14" />{{ t("移除此盘符") }}
                      </button>
                    </div>
                  </div>
                </template>
              </div>
            </article>
          </div>
        </section>

        <div v-if="!filteredServers.length" class="surface-card empty-inline">
          {{ t("没有匹配的驱动器") }}
        </div>
      </div>

      <footer class="workspace-foot">
        <ShieldCheck :size="14" />
        <span>{{ t("密码由 Windows 凭据管理器按服务器加密保管") }}</span>
        <button type="button" class="foot-link" @click="emit('go-settings')">
          {{ t("设置") }}<ChevronRight :size="14" />
        </button>
      </footer>
    </template>
  </div>
</template>
