<script setup lang="ts">
import { t, language } from "../composables/useI18n";
import { Activity, Copy, Check } from "@lucide/vue";
import { ref } from "vue";
import type { LogEntry } from "../types";

const props = defineProps<{
  logs: LogEntry[];
  logLimit: number;
}>();

const copied = ref(false);

function classifyLog(msg: string): "ok" | "error" | "warn" | "info" {
  if (/失败|错误|异常|拒绝|超时|无法|中断/.test(msg)) return "error";
  if (/暂停|占用|断线|清理|重试|断开/.test(msg)) return "warn";
  if (/已连接|成功|恢复|完成|已启动|已保存/.test(msg)) return "ok";
  return "info";
}

function formatTime(ts: number): string {
  return new Date(ts).toLocaleTimeString(language.value, { hour12: false });
}

async function copyAll() {
  if (!props.logs.length) return;
  const text = props.logs
    .map((l) => `[${formatTime(l.time)}] ${t(l.message)}`)
    .join("\n");
  try {
    await navigator.clipboard.writeText(text);
    copied.value = true;
    window.setTimeout(() => (copied.value = false), 1800);
  } catch {
    // Ignore clipboard unavailability
  }
}
</script>

<template>
  <div class="logs-view">
    <div class="logs-meta-bar">
      <p class="section-sub">
        {{ language === "en" ? "The last " + logLimit + " entries are cleared when the agent exits." : "仅保留本次后台运行期间最近 " + logLimit + " 条记录，退出后台后自动清空。" }}
      </p>
      <button
        v-if="logs.length"
        type="button"
        class="btn ghost sm"
        @click="copyAll"
      >
        <Check v-if="copied" :size="14" />
        <Copy v-else :size="14" />
        {{ copied ? t("已复制") : t("复制日志") }}
      </button>
    </div>

    <div class="surface-card logs-card">
      <template v-if="logs.length">
        <div
          v-for="(l, i) in logs"
          :key="`${l.time}-${i}`"
          class="log-row"
        >
          <i class="log-dot" :class="classifyLog(l.message)"></i>
          <time class="log-time">{{ formatTime(l.time) }}</time>
          <span class="log-msg">{{ t(l.message) }}</span>
        </div>
      </template>
      <div v-else class="empty-inline">
        <Activity :size="20" />
        <span>{{ t("暂无活动记录") }}</span>
      </div>
    </div>
  </div>
</template>
