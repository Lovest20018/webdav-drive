<script setup lang="ts">
import { t } from "../composables/useI18n";
import { computed, watch, ref, nextTick } from "vue";
import { X, Eye, EyeOff, AlertTriangle, KeyRound } from "@lucide/vue";
import type { ConfirmMode } from "../types";

const props = defineProps<{
  open: boolean;
  mode: ConfirmMode;
  targetLabel: string;
  password: string;
  passwordVisible: boolean;
  pending: boolean;
  note: string;
  bad: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "submit"): void;
  (e: "update:password", value: string): void;
  (e: "update:passwordVisible", value: boolean): void;
}>();

const passInput = ref<HTMLInputElement>();

const isDanger = computed(
  () => props.mode === "delete_server" || props.mode === "delete_mount",
);

const needsPassword = computed(
  () => props.mode === "connect" || props.mode === "connect_server",
);

const title = computed(() => {
  switch (props.mode) {
    case "delete_server":
      return "删除服务器";
    case "delete_mount":
      return "移除盘符映射";
    case "cleanup":
      return "清理旧映射";
    case "connect_server":
      return "连接全部驱动器";
    case "connect":
      return "连接驱动器";
    default:
      return "";
  }
});

const description = computed(() => {
  switch (props.mode) {
    case "delete_server":
      return "将移除该服务器及其全部目录映射和已保存的密码，服务器文件不受影响。";
    case "delete_mount":
      return "将移除该盘符映射（若为该服务器最后一个盘符，将同时删除服务器与保存的密码），服务器文件不受影响。";
    case "cleanup":
      return "将从 Windows 删除这个盘符记住的旧映射，不会删除服务器文件。";
    default:
      return "请输入该服务器的登录密码：";
  }
});

const submitLabel = computed(() => {
  if (props.pending) return "处理中…";
  switch (props.mode) {
    case "delete_server":
      return "确认删除";
    case "delete_mount":
      return "确认移除";
    case "cleanup":
      return "确认清理";
    default:
      return "连接";
  }
});

watch(
  () => props.open,
  async (isOpen) => {
    if (isOpen && needsPassword.value) {
      await nextTick();
      passInput.value?.focus();
    }
  },
);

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
    class="modal-backdrop"
    @mousedown.self="emit('close')"
    @keydown="onKeydown"
  >
    <div
      class="modal-card"
      role="dialog"
      aria-modal="true"
      :aria-label="t(title)"
    >
      <form @submit.prevent="emit('submit')">
        <div class="modal-head">
          <div class="modal-title-wrap">
            <span class="modal-icon" :class="isDanger ? 'danger' : 'accent'">
              <KeyRound v-if="needsPassword" :size="17" />
              <AlertTriangle v-else :size="17" />
            </span>
            <h2>{{ t(title) }}</h2>
          </div>
          <button
            type="button"
            class="icon-btn"
            :aria-label="t('关闭')"
            @click="emit('close')"
          >
            <X :size="16" />
          </button>
        </div>

        <div class="modal-body">
          <p class="modal-desc">{{ t(description) }}</p>
          <div v-if="targetLabel" class="modal-target">{{ targetLabel }}</div>

          <label v-if="needsPassword" class="field">
            <span class="field-label">{{ t("密码") }}</span>
            <div class="input-group">
              <input
                ref="passInput"
                :type="passwordVisible ? 'text' : 'password'"
                autocomplete="new-password"
                :value="password"
                required
                :placeholder="t('输入密码')"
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

          <div v-if="note" role="status" class="inline-feedback" :class="bad ? 'error' : 'ok'">
            {{ t(note) }}
          </div>
        </div>

        <div class="modal-foot">
          <button
            type="button"
            class="btn secondary"
            :disabled="pending"
            @click="emit('close')"
          >
            {{ t("取消") }}
          </button>
          <button
            type="submit"
            class="btn"
            :class="isDanger ? 'danger' : 'primary'"
            :disabled="pending"
          >
            {{ t(submitLabel) }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
