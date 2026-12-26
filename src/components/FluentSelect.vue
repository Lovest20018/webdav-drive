<script setup lang="ts" generic="T extends string | number">
import { t } from "../composables/useI18n";
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from "vue";
import { ChevronDown, Check } from "@lucide/vue";
import type { SelectOption } from "../types";

const props = withDefaults(
  defineProps<{
    modelValue: T;
    options: Array<SelectOption<T>>;
    disabled?: boolean;
    ariaLabel?: string;
    compact?: boolean;
    placeholder?: string;
  }>(),
  {
    disabled: false,
    ariaLabel: "",
    compact: false,
    placeholder: "请选择",
  },
);

const emit = defineEmits<{
  (e: "update:modelValue", value: T): void;
}>();

const root = ref<HTMLElement>();
const trigger = ref<HTMLButtonElement>();
const open = ref(false);
const dropUp = ref(false);
const activeIdx = ref(-1);

const selected = computed(() =>
  props.options.find((o) => o.value === props.modelValue),
);

watch(
  () => props.disabled,
  (isDisabled) => {
    if (isDisabled) open.value = false;
  },
);

function updatePosition() {
  const el = root.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const spaceBelow = window.innerHeight - rect.bottom;
  const estimatedHeight = Math.min(props.options.length * 36 + 12, 240);
  dropUp.value = spaceBelow < estimatedHeight && rect.top > estimatedHeight;
}

async function toggle() {
  if (props.disabled) return;
  if (open.value) {
    open.value = false;
    return;
  }
  updatePosition();
  const idx = props.options.findIndex((o) => o.value === props.modelValue);
  activeIdx.value = idx >= 0 ? idx : 0;
  open.value = true;
  await nextTick();
}

function choose(value: T) {
  open.value = false;
  if (value !== props.modelValue) {
    emit("update:modelValue", value);
  }
  trigger.value?.focus();
}

function onKeydown(e: KeyboardEvent) {
  if (props.disabled) return;
  if (!open.value) {
    if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
      e.preventDefault();
      void toggle();
    }
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    open.value = false;
    trigger.value?.focus();
    return;
  }
  if (e.key === "ArrowDown") {
    e.preventDefault();
    activeIdx.value = (activeIdx.value + 1) % Math.max(props.options.length, 1);
    return;
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    activeIdx.value =
      (activeIdx.value - 1 + Math.max(props.options.length, 1)) %
      Math.max(props.options.length, 1);
    return;
  }
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    const opt = props.options[activeIdx.value];
    if (opt) choose(opt.value);
  }
}

function onDocPointerDown(e: MouseEvent) {
  if (!open.value) return;
  if (root.value && !root.value.contains(e.target as Node)) {
    open.value = false;
  }
}

onMounted(() => {
  document.addEventListener("mousedown", onDocPointerDown, true);
});

onUnmounted(() => {
  document.removeEventListener("mousedown", onDocPointerDown, true);
});
</script>

<template>
  <div
    ref="root"
    class="fselect"
    :class="{ open, compact, disabled, up: dropUp }"
  >
    <button
      ref="trigger"
      type="button"
      class="fselect-trigger"
      role="combobox"
      aria-haspopup="listbox"
      :aria-expanded="open"
      :aria-label="ariaLabel"
      :disabled="disabled"
      @click="toggle"
      @keydown="onKeydown"
    >
      <span class="fselect-value">
        {{ selected?.label ?? t(placeholder) }}
      </span>
      <ChevronDown class="fselect-caret" :size="14" />
    </button>

    <div
      v-if="open"
      class="fselect-menu"
      role="listbox"
      :aria-label="ariaLabel"
    >
      <button
        v-for="(opt, i) in options"
        :key="String(opt.value)"
        type="button"
        role="option"
        class="fselect-option"
        :class="{
          selected: opt.value === modelValue,
          focused: i === activeIdx,
        }"
        :aria-selected="opt.value === modelValue"
        @mouseenter="activeIdx = i"
        @click="choose(opt.value)"
      >
        <span class="fselect-opt-label">{{ opt.label }}</span>
        <Check v-if="opt.value === modelValue" :size="14" class="fselect-check" />
      </button>
    </div>
  </div>
</template>
