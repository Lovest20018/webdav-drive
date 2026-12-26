<script setup lang="ts">
import { t, language } from "../composables/useI18n";
import { computed } from "vue";
import {
  HardDrive,
  History,
  Settings,
  Sun,
  Moon,
  Monitor,
} from "@lucide/vue";
import Logo from "../Logo.vue";
import type { PageId, ThemeMode } from "../types";
import { startWindowDragging, toggleMaximizeWindow } from "../utils/window";

const props = defineProps<{
  page: PageId;
  ready: boolean;
  fault: string;
  onlineCount: number;
  totalCount: number;
  version: string;
  themeMode: ThemeMode;
}>();

const emit = defineEmits<{
  (e: "navigate", page: PageId): void;
  (e: "cycle-theme"): void;
}>();

const themeLabel = computed(() =>
  props.themeMode === "system"
    ? "跟随系统"
    : props.themeMode === "light"
      ? "浅色模式"
      : "深色模式",
);

function onBrandMouseDown(e: MouseEvent) {
  if (e.button !== 0) return;
  if (e.detail === 2) {
    void toggleMaximizeWindow();
    return;
  }
  void startWindowDragging();
}
</script>

<template>
  <aside class="sidebar">
    <div
      class="brand"
      data-tauri-drag-region
      @mousedown="onBrandMouseDown"
    >
      <Logo />
      <div class="brand-text">
        <strong>WebDAV <span>Drive</span></strong>
      </div>
    </div>

    <nav class="nav" :aria-label="t('主导航')">
      <button
        type="button"
        class="nav-item"
        :class="{ active: page === 'drives' }"
        @click="emit('navigate', 'drives')"
      >
        <HardDrive :size="16" />
        <span class="nav-label">{{ t("我的驱动器") }}</span>
        <span
          v-if="totalCount > 0"
          class="nav-badge"
          :class="{ live: onlineCount > 0 }"
          aria-hidden="true"
        >
          {{ onlineCount }}/{{ totalCount }}
        </span>
      </button>
      <button
        type="button"
        class="nav-item"
        :class="{ active: page === 'logs' }"
        @click="emit('navigate', 'logs')"
      >
        <History :size="16" />
        <span class="nav-label">{{ t("活动日志") }}</span>
      </button>
      <button
        type="button"
        class="nav-item"
        :class="{ active: page === 'settings' }"
        @click="emit('navigate', 'settings')"
      >
        <Settings :size="16" />
        <span class="nav-label">{{ t("设置") }}</span>
      </button>
    </nav>

    <div class="sidebar-footer">
      <button
        type="button"
        class="theme-chip"
        :title="language === 'en' ? 'Switch theme (' + t(themeLabel) + ')' : `切换外观主题（当前：${themeLabel}）`"
        :aria-label="t('切换外观主题')"
        @click="emit('cycle-theme')"
      >
        <Monitor v-if="themeMode === 'system'" :size="14" />
        <Sun v-else-if="themeMode === 'light'" :size="14" />
        <Moon v-else :size="14" />
        <span>{{ t(themeLabel) }}</span>
      </button>

      <div class="agent-card">
        <div class="agent-status">
          <i class="agent-dot" :class="{ lost: fault || !ready }"></i>
          <span>{{
            fault ? t("后台连接中断") : ready ? t("后台运行中") : t("正在启动")
          }}</span>
        </div>
        <small class="ver-tag">v{{ version }}</small>
      </div>
    </div>
  </aside>
</template>
