import { ref, computed } from "vue";
import type { ThemeMode } from "../types";
import { syncNativeWindowTheme } from "../utils/window";

const STORAGE_KEY = "webdav-drive-theme";

function readStoredTheme(): ThemeMode {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw === "light" || raw === "dark" || raw === "system") return raw;
  } catch {
    // Ignore storage errors
  }
  return "system";
}

const themeMode = ref<ThemeMode>("system");
const systemPrefersDark = ref(false);
let initialized = false;

const resolvedTheme = computed<"light" | "dark">(() =>
  themeMode.value === "system"
    ? systemPrefersDark.value
      ? "dark"
      : "light"
    : themeMode.value,
);

function applyDomTheme(instant = false) {
  const actual = resolvedTheme.value;
  if (instant) {
    document.documentElement.classList.add("theme-switching");
  }
  document.documentElement.dataset.theme = actual;
  document.documentElement.style.colorScheme = actual;
  if (instant) {
    // Force style flush so transitions don't lag behind theme tokens
    void document.documentElement.offsetHeight;
    requestAnimationFrame(() => {
      document.documentElement.classList.remove("theme-switching");
    });
  }
  void syncNativeWindowTheme(themeMode.value === "system" ? null : actual);
}

export function initTheme() {
  if (initialized) return;
  initialized = true;
  themeMode.value = readStoredTheme();
  const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
  systemPrefersDark.value = !!mq?.matches;
  applyDomTheme();
  if (mq) {
    const onChange = (e: MediaQueryListEvent) => {
      systemPrefersDark.value = e.matches;
      applyDomTheme(true);
    };
    if (typeof mq.addEventListener === "function") {
      mq.addEventListener("change", onChange);
    }
  }
}

export function setThemeMode(mode: ThemeMode) {
  themeMode.value = mode;
  try {
    window.localStorage.setItem(STORAGE_KEY, mode);
  } catch {
    // Ignore storage errors
  }
  applyDomTheme(true);
}

export function cycleThemeMode() {
  const order: ThemeMode[] = ["system", "light", "dark"];
  const idx = order.indexOf(themeMode.value);
  setThemeMode(order[(idx + 1) % order.length]);
}

export function useTheme() {
  initTheme();
  return {
    themeMode,
    resolvedTheme,
    setThemeMode,
    cycleThemeMode,
  };
}
