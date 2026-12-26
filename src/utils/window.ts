import { getCurrentWindow } from "@tauri-apps/api/window";

function hasTauriWindow(): boolean {
  const internals = (
    window as unknown as { __TAURI_INTERNALS__?: { metadata?: unknown } }
  ).__TAURI_INTERNALS__;
  return !!internals && typeof internals.metadata !== "undefined";
}

export async function minimizeWindow(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    await getCurrentWindow().minimize();
  } catch {
    // Ignore outside real Tauri runtime
  }
}

export async function toggleMaximizeWindow(): Promise<boolean> {
  if (!hasTauriWindow()) return false;
  try {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return await win.isMaximized();
  } catch {
    return false;
  }
}

export async function closeWindow(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    await getCurrentWindow().close();
  } catch {
    // Ignore outside real Tauri runtime
  }
}

export async function startWindowDragging(): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    await getCurrentWindow().startDragging();
  } catch {
    // Ignore outside real Tauri runtime
  }
}

export async function queryWindowMaximized(): Promise<boolean> {
  if (!hasTauriWindow()) return false;
  try {
    return await getCurrentWindow().isMaximized();
  } catch {
    return false;
  }
}

export async function syncNativeWindowTheme(
  theme: "light" | "dark" | null,
): Promise<void> {
  if (!hasTauriWindow()) return;
  try {
    await getCurrentWindow().setTheme(theme);
  } catch {
    // Ignore if unavailable
  }
}

export async function listenWindowResize(
  cb: (maximized: boolean) => void,
): Promise<() => void> {
  if (!hasTauriWindow()) return () => {};
  try {
    const win = getCurrentWindow();
    const unlisten = await win.onResized(async () => {
      try {
        cb(await win.isMaximized());
      } catch {
        // Ignore transient query errors
      }
    });
    return unlisten;
  } catch {
    return () => {};
  }
}
