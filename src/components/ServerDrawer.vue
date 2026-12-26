<script setup lang="ts">
import { t } from "../composables/useI18n";
import { watch, ref, nextTick } from "vue";
import {
  X,
  Eye,
  EyeOff,
  FolderSearch,
  Plus,
  Folder,
  ChevronLeft,
  ChevronRight,
  Check,
  RefreshCw,
} from "@lucide/vue";
import FluentSelect from "./FluentSelect.vue";
import type { FolderItem, SelectOption, ServerDraft } from "../types";

const props = defineProps<{
  open: boolean;
  isEdit: boolean;
  draftServer: ServerDraft;
  password: string;
  passwordVisible: boolean;
  allowInsecureHttp: boolean;
  hasLockedMounts: boolean;
  reusePassword: boolean;
  pending: boolean;
  note: string;
  bad: boolean;
  settingsAutostart: boolean;
  nextFreeDrive: string;
  availableDrivesForRow: (rowIdx: number) => string[];
  browserOpen: boolean;
  browserPath: string;
  browserJump: string;
  browserFolders: FolderItem[];
  browserTruncated: boolean;
  browserLoading: boolean;
  browserError: string;
  browseQuickPaths: string[];
  isFolderMapped: (path: string) => boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "submit"): void;
  (e: "probe"): void;
  (e: "browse", path: string): void;
  (e: "close-browser"): void;
  (e: "update:browserJump", value: string): void;
  (e: "update:password", value: string): void;
  (e: "update:passwordVisible", value: boolean): void;
  (e: "update:allowInsecureHttp", value: boolean): void;
  (e: "toggle-browse-folder", folder: FolderItem): void;
  (e: "add-mount-row"): void;
  (e: "remove-mount-row", index: number): void;
  (e: "remember-changed"): void;
}>();

const nameInput = ref<HTMLInputElement>();

watch(
  () => props.open,
  async (isOpen) => {
    if (isOpen) {
      await nextTick();
      nameInput.value?.focus();
    }
  },
);

function driveOptionsForRow(idx: number): Array<SelectOption<string>> {
  return props.availableDrivesForRow(idx).map((d) => ({
    value: d,
    label: `${d}:`,
  }));
}

function parentPath(p: string): string {
  const parts = p.split("/").filter(Boolean);
  parts.pop();
  return parts.length ? `/${parts.join("/")}` : "/";
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    emit("close");
  }
}
</script>

<template>
  <div
    v-if="open"
    class="drawer-backdrop"
    @mousedown.self="emit('close')"
    @keydown="onKeydown"
  >
    <aside
      class="drawer"
      role="dialog"
      aria-modal="true"
      :aria-label="isEdit ? t('编辑服务器与映射') : t('添加 WebDAV 服务器')"
    >
      <form class="drawer-form" @submit.prevent="emit('submit')">
        <div class="drawer-head">
          <div>
            <h2>{{ isEdit ? t("编辑服务器与映射") : t("添加 WebDAV 服务器") }}</h2>
            <p class="drawer-sub">
              {{ t("配置一次服务器凭据，可为多个远程目录分别分配独立盘符") }}
            </p>
          </div>
          <button
            type="button"
            class="icon-btn"
            :aria-label="t('关闭')"
            @click="emit('close')"
          >
            <X :size="17" />
          </button>
        </div>

        <div class="drawer-body">
          <!-- Section 1: Server Credentials -->
          <section class="drawer-section">
            <div class="drawer-section-title">{{ t("连接信息") }}</div>
            <div class="field-grid-2">
              <label class="field">
                <span class="field-label">{{ t("服务器名称") }}</span>
                <input
                  ref="nameInput"
                  v-model.trim="draftServer.name"
                  :placeholder="t('例如，团队文件库')"
                  maxlength="64"
                  required
                />
              </label>
              <label class="field">
                <span class="field-label">{{ t("用户名") }}</span>
                <input
                  v-model.trim="draftServer.username"
                  autocomplete="off"
                  :placeholder="t('输入服务器账号')"
                  :disabled="hasLockedMounts"
                  required
                />
              </label>
            </div>

            <label class="field">
              <span class="field-label">{{ t("WebDAV 根地址") }}</span>
              <div class="url-row">
                <input
                  type="url"
                  v-model.trim="draftServer.baseUrl"
                  placeholder="https://files.example.com/dav"
                  :disabled="hasLockedMounts"
                  required
                />
                <button
                  type="button"
                  class="btn secondary sm"
                  :disabled="pending || !draftServer.baseUrl"
                  @click="emit('probe')"
                >
                  {{ t("测试地址") }}
                </button>
              </div>
            </label>

            <div
              v-if="draftServer.baseUrl.toLowerCase().startsWith('http:')"
              class="http-warning-box"
            >
              <span class="text-warn">{{ t("HTTP 不加密传输，建议使用 HTTPS。") }}</span>
              <label class="check-row">
                <input
                  type="checkbox"
                  :checked="allowInsecureHttp"
                  @change="
                    emit(
                      'update:allowInsecureHttp',
                      ($event.target as HTMLInputElement).checked,
                    )
                  "
                />
                <span>{{ t("允许在当前 HTTP 明文地址下发送已保存凭据浏览目录（仅限可信内网）") }}</span>
              </label>
            </div>

            <label class="field">
              <span class="field-label">{{ t("密码") }}</span>
              <div class="input-group">
                <input
                  :type="passwordVisible ? 'text' : 'password'"
                  autocomplete="new-password"
                  :value="password"
                  :required="
                    !hasLockedMounts && !reusePassword && draftServer.remember
                  "
                  :placeholder="
                    hasLockedMounts
                      ? t('已连接盘符在线，断开后可修改密码')
                      : !draftServer.remember
                        ? t('不保存，仅用于本次浏览目录（可留空）')
                        : reusePassword
                          ? t('留空沿用已保存密码')
                          : t('输入服务器密码')
                  "
                  :disabled="hasLockedMounts"
                  @input="
                    emit(
                      'update:password',
                      ($event.target as HTMLInputElement).value,
                    )
                  "
                />
                <button
                  type="button"
                  class="icon-btn inline"
                  :aria-label="t('显示或隐藏密码')"
                  @click="emit('update:passwordVisible', !passwordVisible)"
                >
                  <EyeOff v-if="passwordVisible" :size="15" />
                  <Eye v-else :size="15" />
                </button>
              </div>
            </label>

            <label class="check-row">
              <input
                type="checkbox"
                v-model="draftServer.remember"
                :disabled="hasLockedMounts"
                @change="emit('remember-changed')"
              />
              <span>{{ t("记住密码（此服务器下所有目录共用）") }}</span>
            </label>
          </section>

          <!-- Section 2: Directory & Drive Mappings -->
          <section class="drawer-section">
            <div class="mounts-header">
              <div class="mounts-title-wrap">
                <span class="drawer-section-title">{{ t("目录与盘符映射") }}</span>
                <span class="count-badge">{{ draftServer.mounts.length }}</span>
              </div>
              <div class="mounts-actions">
                <button
                  type="button"
                  class="btn soft sm"
                  :disabled="pending || browserLoading || !draftServer.baseUrl"
                  @click="emit('browse', '/')"
                >
                  <FolderSearch :size="14" />{{ t("浏览服务器目录") }}
                </button>
                <button
                  type="button"
                  class="btn secondary sm"
                  :disabled="pending || !nextFreeDrive"
                  @click="emit('add-mount-row')"
                >
                  <Plus :size="14" />{{ t("添加目录行") }}
                </button>
              </div>
            </div>

            <!-- Inline WebDAV Folder Browser -->
            <div v-if="browserOpen" class="browser-panel">
              <div class="browser-bar">
                <div class="browser-jump">
                  <Folder :size="14" />
                  <input
                    :value="browserJump"
                    :aria-label="t('浏览起点目录')"
                    :placeholder="t('/ 或 /dav')"
                    @input="
                      emit(
                        'update:browserJump',
                        ($event.target as HTMLInputElement).value,
                      )
                    "
                    @keydown.enter.prevent="emit('browse', browserJump)"
                  />
                  <button
                    type="button"
                    class="btn secondary xs"
                    :disabled="browserLoading"
                    @click="emit('browse', browserJump)"
                  >
                    {{ t("前往") }}
                  </button>
                </div>
                <div class="browser-btns">
                  <button
                    v-if="browserPath !== '/'"
                    type="button"
                    class="btn ghost xs"
                    :disabled="browserLoading"
                    @click="emit('browse', parentPath(browserPath))"
                  >
                    <ChevronLeft :size="13" />{{ t("上级") }}
                  </button>
                  <button
                    type="button"
                    class="icon-btn sm"
                    :aria-label="t('刷新目录')"
                    :title="t('刷新')"
                    :disabled="browserLoading"
                    @click="emit('browse', browserPath)"
                  >
                    <RefreshCw :size="13" />
                  </button>
                  <button
                    type="button"
                    class="icon-btn sm"
                    :aria-label="t('收起目录浏览')"
                    :title="t('收起')"
                    @click="emit('close-browser')"
                  >
                    <X :size="14" />
                  </button>
                </div>
              </div>

              <div v-if="browseQuickPaths.length > 1" class="browser-quick">
                <span>{{ t("快捷起点：") }}</span>
                <button
                  v-for="qp in browseQuickPaths"
                  :key="qp"
                  type="button"
                  class="quick-chip"
                  @click="emit('browse', qp)"
                >
                  {{ qp }}
                </button>
              </div>

              <div v-if="browserLoading" class="browser-state">
                {{ t("正在通过 WebDAV 读取服务器目录…") }}
              </div>
              <div v-else-if="browserError" class="browser-state error">
                {{ t(browserError) }}
              </div>
              <div v-else-if="!browserFolders.length" class="browser-state">
                {{ t("当前路径下没有子文件夹") }}
              </div>
              <div v-else class="browser-list">
                <div
                  v-for="f in browserFolders"
                  :key="f.path"
                  class="browser-item"
                  :class="{ checked: isFolderMapped(f.path) }"
                >
                  <label class="browser-check">
                    <input
                      type="checkbox"
                      :checked="isFolderMapped(f.path)"
                      @change="emit('toggle-browse-folder', f)"
                    />
                    <Folder :size="15" class="folder-ico" />
                    <span class="folder-name" :title="f.path">{{ f.name }}</span>
                    <code class="folder-path">{{ f.path }}</code>
                  </label>
                  <button
                    type="button"
                    class="enter-btn"
                    @click="emit('browse', f.path)"
                  >
                    {{ t("进入") }}<ChevronRight :size="13" />
                  </button>
                </div>
                <small v-if="browserTruncated" class="browser-truncated">
                  {{ t("目录数量较多，仅显示前 500 项，也可直接在下方手动输入路径。") }}
                </small>
              </div>
            </div>

            <!-- Mapping Table -->
            <div class="mount-table-head">
              <span>{{ t("显示名称") }}</span>
              <span>{{ t("远程目录") }}</span>
              <span>{{ t("盘符") }}</span>
              <span>{{ t("自动") }}</span>
              <span></span>
            </div>

            <div class="mount-list">
              <div
                v-for="(m, idx) in draftServer.mounts"
                :key="idx"
                class="mount-row"
              >
                <input
                  v-model.trim="m.name"
                  :placeholder="t('显示名称，如 设计资料')"
                  :aria-label="t('目录显示名称')"
                  maxlength="48"
                  required
                />
                <input
                  v-model.trim="m.path"
                  class="mono"
                  :placeholder="t('/子目录路径')"
                  :aria-label="t('子目录路径')"
                  :disabled="!!m.locked"
                  required
                />
                <FluentSelect
                  v-model="m.drive"
                  compact
                  :aria-label="t('分配盘符')"
                  :options="driveOptionsForRow(idx)"
                  :disabled="!!m.locked"
                />
                <label
                  class="mini-auto"
                  :title="
                    draftServer.remember
                      ? t('登录后自动连接并断线恢复')
                      : t('需先勾选记住密码')
                  "
                >
                  <input
                    type="checkbox"
                    v-model="m.auto"
                    :disabled="!draftServer.remember"
                  />
                  <span>{{ t("自动") }}</span>
                </label>
                <button
                  type="button"
                  class="icon-btn sm"
                  :aria-label="t('移除此映射行')"
                  :disabled="draftServer.mounts.length <= 1 || !!m.locked"
                  @click="emit('remove-mount-row', idx)"
                >
                  <X :size="14" />
                </button>
              </div>
            </div>

            <p v-if="hasLockedMounts" class="section-hint">
              {{ t("已连接的盘符已锁定路径、盘符和服务器登录信息，你仍可直接新增其他目录映射，或修改名称与自动连接。") }}
            </p>
            <p
              v-else-if="
                draftServer.mounts.some((m) => m.auto) && !settingsAutostart
              "
              class="section-hint"
            >
              {{ t("提示：如需重启电脑后自动挂载，请在「设置」中开启「随 Windows 登录自动启动」。") }}
            </p>
          </section>
        </div>

        <div class="drawer-foot">
          <div
            v-if="note"
            role="status"
            class="inline-feedback drawer-feedback"
            :class="bad ? 'error' : 'ok'"
          >
            {{ t(note) }}
          </div>
          <div class="drawer-actions">
            <button
              type="button"
              class="btn secondary"
              :disabled="pending"
              @click="emit('close')"
            >
              {{ t("取消") }}
            </button>
            <button type="submit" class="btn primary" :disabled="pending">
              <Check :size="15" />
              {{ pending ? t("处理中…") : t("保存服务器") }}
            </button>
          </div>
        </div>
      </form>
    </aside>
  </div>
</template>
