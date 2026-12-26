<script setup lang="ts">
import { t } from "../composables/useI18n";
import { ref, onMounted, onUnmounted } from "vue";
import {
  minimizeWindow,
  toggleMaximizeWindow,
  closeWindow,
  startWindowDragging,
  queryWindowMaximized,
  listenWindowResize,
} from "../utils/window";

const maximized = ref(false);
let unlisten: (() => void) | null = null;

onMounted(async () => {
  maximized.value = await queryWindowMaximized();
  unlisten = await listenWindowResize((m) => {
    maximized.value = m;
  });
});

onUnmounted(() => {
  unlisten?.();
});

async function onToggleMax() {
  maximized.value = await toggleMaximizeWindow();
}

function onDragMouseDown(e: MouseEvent) {
  if (e.button !== 0) return;
  const el = e.target as HTMLElement | null;
  if (el?.closest("button, input, a, [data-no-drag]")) return;
  if (e.detail === 2) {
    void onToggleMax();
    return;
  }
  void startWindowDragging();
}
</script>

<template>
  <div
    class="titlebar"
    data-tauri-drag-region
    @mousedown="onDragMouseDown"
  >
    <div class="titlebar-drag" data-tauri-drag-region></div>
    <div class="win-controls" data-no-drag>
      <button
        type="button"
        class="win-btn"
        :aria-label="t('最小化窗口')"
        :title="t('最小化')"
        @click="minimizeWindow"
      >
        <svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true">
          <path d="M2 6h8" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
        </svg>
      </button>
      <button
        type="button"
        class="win-btn"
        :aria-label="maximized ? t('还原窗口') : t('最大化窗口')"
        :title="maximized ? t('还原') : t('最大化')"
        @click="onToggleMax"
      >
        <svg
          v-if="!maximized"
          viewBox="0 0 12 12"
          width="11"
          height="11"
          aria-hidden="true"
        >
          <rect
            x="2.2"
            y="2.2"
            width="7.6"
            height="7.6"
            rx="1.2"
            fill="none"
            stroke="currentColor"
            stroke-width="1.15"
          />
        </svg>
        <svg
          v-else
          viewBox="0 0 12 12"
          width="11"
          height="11"
          aria-hidden="true"
        >
          <path
            d="M3.8 3.6V2.7c0-.5.4-.9.9-.9h4.6c.5 0 .9.4.9.9v4.6c0 .5-.4.9-.9.9h-.9"
            fill="none"
            stroke="currentColor"
            stroke-width="1.1"
          />
          <rect
            x="1.8"
            y="3.8"
            width="6.4"
            height="6.4"
            rx="1"
            fill="none"
            stroke="currentColor"
            stroke-width="1.1"
          />
        </svg>
      </button>
      <button
        type="button"
        class="win-btn close"
        :aria-label="t('关闭窗口')"
        :title="t('关闭窗口（后台继续驻留托盘）')"
        @click="closeWindow"
      >
        <svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true">
          <path
            d="M2.5 2.5l7 7M9.5 2.5l-7 7"
            stroke="currentColor"
            stroke-width="1.2"
            stroke-linecap="round"
          />
        </svg>
      </button>
    </div>
  </div>
</template>
