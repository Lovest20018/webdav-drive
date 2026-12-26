import pkg from "../package.json" with { type: "json" };
import { chromium } from "@playwright/test";
import { preview } from "vite";
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";

const server = await preview({ preview: { host: "127.0.0.1", port: 0 } });
let browser;
try {
  browser = await chromium.launch({ channel: "msedge" });
  const page = await browser.newPage({
    viewport: { width: 1040, height: 720 },
  });
  page.setDefaultTimeout(4000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));

  await page.addInitScript((version) => {
    let servers = [];
    let nextId = 1;
    let logs = [
      { time: 1735084800000, message: "模拟活动记录" },
      { time: 1735084800001, event: "disconnectFailed", drive: "Z", name: "设置", error: "驱动器正在使用，请关闭相关文件和窗口后重试" },
      { time: 1735084800002, message: "Z: 设置 · 已开启自动连接" },
    ];
    let systemLanguage = sessionStorage.getItem("mock-system-language") || "en";
    window.setSystemLanguage = (lang) => { systemLanguage = lang; };
    let settings = {
      language: sessionStorage.getItem("mock-agent-language") || undefined,
      autostart: false,
      startMinimized: true,
      autoReconnect: true,
      checkIntervalSecs: 60,
      retryBaseSecs: 5,
      maxRetries: 5,
      logLimit: 120,
    };
    let settingsVersion = 1;
    let diag = {
      webclient: {
        state: "stopped",
        startType: "manual",
        detail: "当前未运行（按需启动模式），挂载时 Windows 会尝试自动拉起",
      },
      startup: {
        registered: false,
        pathMatches: true,
        minimized: true,
        command: "",
        readError: null,
      },
      dataDir: "C:\\Users\\demo\\AppData\\Local\\WebDAVDrive3",
      cacheDir: "C:\\Users\\demo\\AppData\\Local\\com.webdavdrive.desktop\\EBWebView",
      cacheBytes: 14_800_000,
      cacheClearable: true,
      cacheTruncated: false,
      cacheReason: "",
      pendingCacheClear: false,
      version,
      projectUrl: "https://github.com/Lovest20018/webdav-drive",
    };
    let failDiagOnce = false;
    let timeoutSaveAfterCommitOnce = false;
    let armHoldList = false;
    let heldListRelease = null;
    let listInterceptedResolve = null;
    let listIntercepted = null;
    let listCount = 0;
    let armHoldBrowse = false;
    let heldBrowseRelease = null;
    let browseInterceptedResolve = null;
    let browseIntercepted = null;

    const findMount = (drive) => {
      for (const s of servers) {
        const m = s.mounts.find((x) => x.drive === drive);
        if (m) return { s, m };
      }
      return null;
    };

    window.setMount = (drive, patch) => {
      const hit = findMount(drive);
      if (hit) Object.assign(hit.m, patch);
    };
    window.setDiag = (patch) => Object.assign(diag, patch);
    window.setFailDiagOnce = () => {
      failDiagOnce = true;
    };
    window.setTimeoutSaveAfterCommitOnce = () => {
      timeoutSaveAfterCommitOnce = true;
    };
    window.getBackendSettings = () => ({ ...settings, settingsVersion });
    window.getListCount = () => listCount;
    window.armHoldList = () => {
      armHoldList = true;
      heldListRelease = null;
      listIntercepted = new Promise((r) => (listInterceptedResolve = r));
    };
    window.waitListIntercepted = () => listIntercepted;
    window.releaseHeldList = () => {
      if (!heldListRelease) throw new Error("No held list request to release");
      const r = heldListRelease;
      heldListRelease = null;
      r();
    };
    window.armHoldBrowse = () => {
      armHoldBrowse = true;
      heldBrowseRelease = null;
      browseIntercepted = new Promise((r) => (browseInterceptedResolve = r));
    };
    window.waitBrowseIntercepted = () => browseIntercepted;
    window.releaseHeldBrowse = () => {
      if (!heldBrowseRelease) throw new Error("No held browse request to release");
      const r = heldBrowseRelease;
      heldBrowseRelease = null;
      r();
    };

    window.__TAURI_INTERNALS__ = {
      invoke: async (_, { payload: p }) => {
        if (p.op === "probe") return { message: "WebDAV 服务可用 · 207" };
        if (p.op === "browse") {
          if (armHoldBrowse) {
            armHoldBrowse = false;
            const gate = new Promise((r) => (heldBrowseRelease = r));
            browseInterceptedResolve?.();
            await gate;
            return {
              path: "/",
              folders: [{ name: "过期服务器A目录", path: "/stale-server-a" }],
              truncated: false,
            };
          }
          const map = {
            "/": [
              { name: "设计资料库", path: "/design" },
              { name: "团队共享", path: "/team" },
              { name: "个人云盘", path: "/home" },
              { name: "Design", path: "/Design" },
            ],
            "/design": [{ name: "素材库", path: "/design/assets" }],
          };
          return {
            path: p.path || "/",
            folders: map[p.path || "/"] || [],
            truncated: false,
          };
        }
        if (p.op === "list") {
          listCount += 1;
          if (armHoldList) {
            armHoldList = false;
            const snapshot = {
              servers: JSON.parse(JSON.stringify(servers)),
              used: 4,
              logs: [],
              systemLanguage,
              settings: { ...settings },
              settingsVersion,
            };
            const gate = new Promise((r) => (heldListRelease = r));
            listInterceptedResolve?.();
            await gate;
            return snapshot;
          }
        }
        if (p.op === "save_server") {
          const id = p.serverId || `srv-${nextId++}`;
          const prev = servers.find((s) => s.id === id);
          const base = p.server.baseUrl.replace(/\/+$/, "");
          const mounts = p.server.mounts.map((m) => {
            const oldM = prev?.mounts.find(
              (om) => om.drive === m.drive && om.path === m.path,
            );
            const path = m.path.startsWith("/") ? m.path : `/${m.path}`;
            return {
              ...m,
              path,
              address: path === "/" ? base : `${base}${path}`,
              status: oldM?.status || "offline",
              paused: oldM?.paused || false,
              error: oldM?.error || null,
            };
          });
          const next = { ...p.server, id, baseUrl: base, mounts };
          const idx = servers.findIndex((s) => s.id === id);
          if (idx < 0) servers.push(next);
          else servers[idx] = next;
          return { message: `服务器「${next.name}」配置已更新` };
        }
        if (p.op === "delete_server") {
          servers = servers.filter((s) => s.id !== p.serverId);
          return { message: "已删除服务器" };
        }
        if (p.op === "delete_mount") {
          for (const s of servers) {
            s.mounts = s.mounts.filter((m) => m.drive !== p.drive);
          }
          servers = servers.filter((s) => s.mounts.length > 0);
          return { message: `已移除映射 ${p.drive}:` };
        }
        if (p.op === "toggle_auto") {
          const hit = findMount(p.drive);
          hit.m.auto = p.enabled;
          hit.m.paused = false;
          return { message: `已${p.enabled ? "开启" : "关闭"}自动连接` };
        }
        if (p.op === "connect") {
          findMount(p.drive).m.status = "online";
        }
        if (p.op === "disconnect") {
          findMount(p.drive).m.status = "offline";
        }
        if (p.op === "cleanup") {
          findMount(p.drive).m.status = "offline";
        }
        if (p.op === "connect_server") {
          const s = servers.find((x) => x.id === p.serverId);
          s.mounts.forEach((m) => (m.status = "online"));
        }
        if (p.op === "disconnect_server") {
          const s = servers.find((x) => x.id === p.serverId);
          s.mounts.forEach((m) => (m.status = "offline"));
        }
        if (p.op === "save_settings") {
          if (
            typeof p.expectedSettingsVersion === "number" &&
            p.expectedSettingsVersion !== settingsVersion
          ) {
            throw new Error("设置已更新，请刷新后重试");
          }
          settings = { ...settings, ...p.settings };
          if (settings.language) sessionStorage.setItem("mock-agent-language", settings.language);
          settingsVersion += 1;
          diag.startup.registered = settings.autostart;
          diag.startup.minimized = settings.startMinimized;
          if (timeoutSaveAfterCommitOnce) {
            timeoutSaveAfterCommitOnce = false;
            throw new Error("后台响应超时，操作结果未知，请刷新确认");
          }
          return {
            message: "设置已保存",
            systemLanguage,
            settings: { ...settings },
            settingsVersion,
          };
        }
        if (p.op === "sync_startup") {
          diag.startup.registered = settings.autostart;
          diag.startup.pathMatches = true;
          diag.startup.minimized = settings.startMinimized;
          return { message: "开机启动项已同步为当前程序路径" };
        }
        if (p.op === "diagnostics") {
          if (failDiagOnce) {
            failDiagOnce = false;
            throw new Error("模拟诊断失败");
          }
          return {
            ...JSON.parse(JSON.stringify(diag)),
            systemLanguage,
            settings: { ...settings },
            settingsVersion,
          };
        }
        if (p.op === "start_webclient") {
          diag.webclient = {
            state: "running",
            startType: "manual",
            detail: "WebClient 服务运行正常，可挂载 WebDAV 驱动器",
          };
          return { webclient: diag.webclient, message: diag.webclient.detail };
        }
        if (p.op === "schedule_cache_clear") {
          diag.pendingCacheClear = true;
          return {
            pendingCacheClear: true,
            message: "已安排清理，关闭管理窗口后将自动清理磁盘缓存",
          };
        }
        if (p.op === "resume_auto") {
          servers.forEach((s) =>
            s.mounts.forEach((m) => {
              if (m.auto) m.paused = false;
            }),
          );
          return { message: "正在恢复所有自动连接" };
        }
        if (p.op === "clear_logs") {
          logs = [];
          return { message: "活动日志已清空" };
        }
        if (p.op === "open_data_dir" || p.op === "open_project_url") {
          return { message: "" };
        }
        return {
          servers: JSON.parse(JSON.stringify(servers)),
          used: 4,
          logs: p.logs ? JSON.parse(JSON.stringify(logs)) : [],
          systemLanguage,
          settings: { ...settings },
          settingsVersion,
        };
      },
    };
  }, pkg.version);

  await page.goto(server.resolvedUrls.local[0]);
  const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
  const chooseLanguage = (name) => page.getByRole("radio", { name, exact: true }).click();
  await heading("Connect your first WebDAV server");
  await page.evaluate(() => sessionStorage.setItem("mock-system-language", "zh-CN"));
  await page.reload();
  await heading("连接你的第一台 WebDAV 服务器");
  await page.evaluate(() => {
    localStorage.setItem("webdav-drive-language", "en");
    sessionStorage.removeItem("mock-agent-language");
  });
  await page.reload();
  await page.waitForFunction(() => window.getBackendSettings().language === "en");
  await heading("Connect your first WebDAV server");
  await page.evaluate(() => {
    localStorage.removeItem("webdav-drive-language");
    sessionStorage.clear();
  });
  await page.reload();
  await heading("Connect your first WebDAV server");
  console.log("PASS native language default and migration of a saved English preference");
  await page.getByRole("button", {name: "Activity Log", exact: true}).click();
  await page.getByText("Z: 设置 · Disconnect failed · Drive in use.", {exact: false}).waitFor();
  await page.getByText("Z: 设置 · Auto-connect enabled", {exact: true}).waitFor();
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  await heading("Appearance and theme");
  await page.getByText(pkg.license, {exact: true}).waitFor();
  await page.getByText("v" + pkg.version, {exact: true}).first().waitFor();
  await page.getByText("1 min (recommended)", {exact: true}).waitFor();
  assert.doesNotMatch((await page.locator("main").innerText()).replace("简体中文", ""), /\p{Script=Han}/u);
  const mode = (value) => page.locator('[data-language="' + value + '"]');
  assert.equal(await mode("system").getAttribute("aria-checked"), "true");
  await page.evaluate(() => window.setSystemLanguage("zh-CN"));
  await page.getByRole("button", { name: "Refresh status", exact: true }).click();
  await heading("外观与主题");
  await chooseLanguage("English");
  await heading("Appearance and theme");
  assert.equal(await page.evaluate(() => window.getBackendSettings().language), "en");
  await mode("system").click();
  await heading("外观与主题");
  assert.equal(await page.evaluate(() => window.getBackendSettings().language), "system");
  await chooseLanguage("简体中文");
  await page.waitForFunction(() => window.getBackendSettings().language === "zh-CN");
  await heading("外观与主题");
  assert.equal(await page.locator("html").getAttribute("lang"), "zh-CN");
  await page.reload();
  await heading("我的驱动器");
  await page.getByRole("button", {name: "设置", exact: true}).click();
  await chooseLanguage("English");
  await heading("Appearance and theme");
  await page.reload();
  await heading("My Drives");
  assert.equal(await page.locator("html").getAttribute("lang"), "en");
  // Hold the pre-save snapshot. The successful save must request a fresh list
  // without waiting for the periodic timer.
  await page.evaluate(() => window.armHoldList());
  await page.getByRole("button", { name: "Refresh status", exact: true }).click();
  await page.evaluate(() => window.waitListIntercepted());
  await page.getByRole("button", { name: "Add server", exact: true }).first().click();
  await page.getByLabel("Server name").fill("设置");
  await page.getByLabel("WebDAV root URL").fill("https://files.example.com/dav");
  await page.getByLabel("Username").fill("demo");
  await page.getByPlaceholder("Enter server password").fill("example");
  await page.getByRole("button", { name: "Browse folders" }).click();
  await page.locator(".browser-item").first().locator("input").check();
  const upper = page.locator(".browser-item").last().locator("input");
  assert.equal(await upper.isChecked(), false);
  await upper.check();
  assert.equal(await page.locator(".mount-row").count(), 2);
  assert.equal(await page.locator(".browser-item").first().locator("input").isChecked(), true);
  await upper.uncheck();
  assert.equal(await page.locator(".mount-row").count(), 1);
  await page.getByRole("button", { name: "Save server" }).click();
  await page.getByLabel("Server name").waitFor({ state: "hidden" });
  await page.evaluate(() => window.releaseHeldList());
  await page.locator(".server-title-row strong").filter({hasText: /^设置$/}).waitFor({timeout: 1500});
  await page.getByRole("button", { name: "Settings", exact: true }).first().click();
  await chooseLanguage("简体中文");
  await heading("外观与主题");
  await page.reload();
  console.log("PASS English settings, bilingual switching across reloads, original server names");
  await page.getByText("连接你的第一台 WebDAV 服务器").waitFor();
  mkdirSync(".tools", { recursive: true });
  const shot = async (name) =>
    page.screenshot({ path: ".tools/" + name + ".png" });
  await shot("empty");

  const click = async (name) =>
    page.getByRole("button", { name, exact: true }).first().click();

  // Verify M-07 browse race: slow browse for server A must be discarded when URL changes to server B
  await click("添加服务器");
  await page.getByLabel("服务器名称").fill("团队文件库");
  await page.getByLabel("用户名").fill("alice");
  await page.getByLabel("WebDAV 根地址").fill("https://server-a.example.com/dav");
  await page.evaluate(() => window.armHoldBrowse());
  await click("浏览服务器目录");
  await page.evaluate(() => window.waitBrowseIntercepted());
  await page.getByLabel("WebDAV 根地址").fill("https://files.example.com/dav");
  await page.evaluate(() => window.releaseHeldBrowse());
  await page.waitForTimeout(80);
  assert.equal(await page.getByText("过期服务器A目录").count(), 0);

  await page.getByPlaceholder("输入服务器密码").fill("example");
  await click("测试地址");
  await page.getByText("WebDAV 服务可用 · 207").waitFor();

  // Browse folders via PROPFIND Depth:1 and check 3 folders
  await click("浏览服务器目录");
  await page.getByText("设计资料库", { exact: true }).waitFor();
  await page.locator(".browser-item").nth(0).locator("input[type=checkbox]").check();
  await page.locator(".browser-item").nth(1).locator("input[type=checkbox]").check();
  await page.locator(".browser-item").nth(2).locator("input[type=checkbox]").check();
  // Enable auto-connect on the first mount
  await page.locator(".mount-row").first().locator(".mini-auto input").check();
  await shot("form");
  await click("保存服务器");

  await page.getByText("团队文件库", { exact: true }).waitFor();
  assert.equal(await page.locator("article").count(), 3);

  // Batch connect all mounts on this server, then disconnect two and test online edit locks (H-04)!
  await click("全部连接");
  assert.equal(await page.getByRole("button", { name: "打开", exact: true }).count(), 3);
  await page.locator("article").nth(1).getByRole("button", { name: "断开连接" }).click();
  await page.locator("article").nth(2).getByRole("button", { name: "断开连接" }).click();
  await shot("list");

  // Online edit: Z: is online -> baseUrl, username, password, AND remember checkbox must ALL be locked (H-04)!
  await click("管理映射");
  assert(await page.getByLabel("WebDAV 根地址").isDisabled());
  assert(await page.getByLabel("用户名").isDisabled());
  assert(await page.getByPlaceholder("已连接盘符在线，断开后可修改密码").isDisabled());
  assert(await page.getByLabel("记住密码（此服务器下所有目录共用）").isDisabled());
  assert(
    await page
      .locator(".mount-row")
      .first()
      .getByRole("combobox", { name: "分配盘符" })
      .isDisabled(),
  );
  await click("浏览服务器目录");
  await page.locator(".browser-item").first().getByRole("button", { name: "进入" }).click();
  await page.getByText("素材库", { exact: true }).waitFor();
  await page.locator(".browser-item").first().locator("input[type=checkbox]").check();
  await click("保存服务器");
  assert.equal(await page.locator("article").count(), 4);

  // Remove the newly added offline mount (W:) while Z: stays online
  await page.locator("article").nth(3).getByRole("button", { name: "更多操作" }).click();
  await click("移除此盘符");
  await click("确认移除");
  assert.equal(await page.locator("article").count(), 3);

  // Test L-02 + restored one-time password connect flow: add a non-remembered server, enter temp browse password, connect with one-time password
  await click("添加服务器");
  await page.getByLabel("服务器名称").fill("临时盘");
  await page.getByLabel("用户名").fill("guest");
  await page.getByLabel("WebDAV 根地址").fill("https://temp.example.com:8443/dav");
  await page.getByLabel("记住密码（此服务器下所有目录共用）").uncheck();
  // Password input stays enabled for browsing even when remember=false (L-02)!
  const tempPass = page.getByPlaceholder("不保存，仅用于本次浏览目录（可留空）");
  assert(!(await tempPass.isDisabled()));
  await tempPass.fill("temp-browse-only");
  await page.locator(".mount-row").first().getByLabel("目录显示名称").fill("公共目录");
  await page.locator(".mount-row").first().getByLabel("子目录路径").fill("/DavRoot/Alice/Photos");
  // Verify quick-path chip preserves exact directory casing (R2-M04)
  await click("浏览服务器目录");
  await page.getByRole("button", { name: "/DavRoot/Alice", exact: true }).waitFor();
  await click("保存服务器");
  await page.getByText("临时盘", { exact: true }).waitFor();
  await page.locator(".server-card").nth(1).getByRole("button", { name: "连接" }).click();
  await page.getByRole("dialog").getByPlaceholder("输入密码").fill("one-time");
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "连接", exact: true })
    .click();
  await page.locator(".server-card").nth(1).getByRole("button", { name: "打开", exact: true }).waitFor();
  await page.locator(".server-card").nth(1).getByRole("button", { name: "断开连接" }).click();
  await page.getByRole("button", { name: "服务器 临时盘 更多操作" }).click();
  await click("删除服务器");
  await click("确认删除");
  await page.getByText("临时盘", { exact: true }).waitFor({ state: "hidden" });

  // Verify stale list response on Drives page is rejected by version filter (R-10 / M-02)
  await page.evaluate(() => window.armHoldList());
  await click("刷新状态");
  await page.evaluate(() => window.waitListIntercepted());
  await page.getByRole("switch", { name: "自动连接总开关" }).click();
  await page.getByText("自动(总关)").waitFor();
  const heldCount = await page.evaluate(() => window.getListCount());
  await click("刷新状态");
  await click("刷新状态");
  await page.evaluate(() => window.releaseHeldList());
  await page.waitForFunction((n) => window.getListCount() > n, heldCount, { timeout: 1500 });
  assert.equal(await page.evaluate(() => window.getListCount()), heldCount + 1);
  await page.getByText("已刷新盘符状态").waitFor();
  assert.equal(
    await page.getByRole("switch", { name: "自动连接总开关" }).getAttribute("aria-checked"),
    "false",
  );
  const countBefore = await page.evaluate(() => window.getListCount());
  await click("刷新状态");
  await page.waitForFunction((c) => window.getListCount() > c, countBefore);
  await page.getByRole("switch", { name: "自动连接总开关" }).click();
  await page.getByRole("button", { name: "自动连接", exact: true }).waitFor();

  // Settings page: unique SVG IDs, R-05 timeout resync, R-04 startup sync, M-08 error toast, H-01 cache guard
  await click("设置");
  await page.getByText("随 Windows 登录自动启动", { exact: true }).waitFor();
  const svgIds = await page.evaluate(() =>
    Array.from(document.querySelectorAll("svg.logo-mark linearGradient, svg.logo-mark radialGradient")).map((el) => el.id),
  );
  assert.equal(new Set(svgIds).size, svgIds.length);
  await shot("settings");

  const autostartSwitch = page.getByRole("switch", {
    name: "随 Windows 登录自动启动",
  });
  assert.equal(await autostartSwitch.getAttribute("aria-checked"), "false");
  await page.evaluate(() => window.setTimeoutSaveAfterCommitOnce());
  await autostartSwitch.click();
  await page.waitForFunction(
    () =>
      document
        .querySelector('[aria-label="随 Windows 登录自动启动"]')
        ?.getAttribute("aria-checked") === "true",
  );
  // Verify theme switcher (Light / Dark / System) and capture dark-mode preview
  await page.getByRole("radio", { name: "深色" }).click();
  assert.equal(
    await page.evaluate(() => document.documentElement.dataset.theme),
    "dark",
  );
  await shot("settings-dark");
  await click("我的驱动器");
  await page.waitForTimeout(180);
  await shot("list-dark");
  await click("设置");
  await page.getByRole("radio", { name: "浅色" }).click();
  assert.equal(
    await page.evaluate(() => document.documentElement.dataset.theme),
    "light",
  );
  await page.getByRole("radio", { name: "跟随系统" }).first().click();

  await page.getByRole("combobox", { name: "活动日志保留条数" }).click();
  await page.getByRole("option", { name: "300 条" }).click();
  await page.getByText("设置已保存").waitFor();
  const backendAfter = await page.evaluate(() => window.getBackendSettings());
  assert.equal(backendAfter.autostart, true);
  assert.equal(backendAfter.logLimit, 300);

  await page.evaluate(() =>
    window.setDiag({
      startup: {
        registered: true,
        pathMatches: true,
        minimized: false,
        command: "",
        readError: null,
      },
    }),
  );
  await click("刷新状态");
  await page.getByRole("button", { name: "同步启动项" }).click();
  await page.getByRole("button", { name: "同步启动项" }).waitFor({ state: "hidden" });

  await page.evaluate(() => window.setFailDiagOnce());
  await click("刷新状态");
  await page.getByText("模拟诊断失败").waitFor();

  await page.evaluate(() =>
    window.setDiag({ cacheClearable: false, cacheReason: "检测到自定义目录" }),
  );
  await click("刷新状态");
  await page.getByText("检测到自定义目录").waitFor();
  assert(await page.getByRole("button", { name: "清理界面缓存" }).isDisabled());
  await page.evaluate(() =>
    window.setDiag({ cacheClearable: true, cacheReason: "" }),
  );
  await click("刷新状态");
  await click("尝试启动");
  await page.getByText("运行中", { exact: true }).waitFor();
  await click("清理界面缓存");
  await page.getByRole("button", { name: "已安排清理" }).waitFor();
  await page
    .getByText("https://github.com/Lovest20018/webdav-drive", { exact: true })
    .waitFor();
  await click("访问 GitHub");

  // Back to Drives: responsive viewport, restored error/occupied/stale/cleanup regressions, search, logs
  await click("我的驱动器");
  await page.setViewportSize({ width: 760, height: 560 });
  await shot("small");
  assert(
    await page.locator("main").evaluate((e) => e.scrollWidth <= e.clientWidth),
  );
  // Reset viewport for crisp assertions & ensure no overflow at min width
  assert(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= window.innerWidth,
    ),
  );
  // Error filter & occupied state regression
  await page.evaluate(() => window.setMount("Z", { error: "文件占用" }));
  await click("刷新状态");
  await page.getByText("文件占用").waitFor();
  await page.locator(".filters button").nth(3).click();
  assert.equal(await page.locator("article").count(), 1);
  await page.locator(".filters button").nth(0).click();
  await page.evaluate(() => window.setMount("Z", { status: "occupied", error: null }));
  await click("刷新状态");
  await page.getByText("盘符占用").waitFor();

  // Stale state, resume auto, and cleanup old mapping regression
  await page.evaluate(() => window.setMount("Z", { status: "stale", paused: true }));
  await click("刷新状态");
  await page.getByText("已暂停自动").waitFor();
  await click("立即恢复");
  await page.getByText("正在恢复所有自动连接").waitFor();
  await page.locator("article").first().getByRole("button", { name: "更多操作" }).click();
  await click("清理旧映射");
  await click("确认清理");
  await page.getByText("已断线", { exact: true }).waitFor({ state: "hidden" });

  await page.getByLabel("搜索驱动器").fill("个人");
  assert.equal(await page.locator("article").count(), 1);
  await click("活动日志");
  await page.getByText("模拟活动记录").waitFor();
  await click("清空日志");
  await page.getByText("暂无活动记录").waitFor();

  assert.deepEqual(errors, []);
  console.log(
    "PASS Vue v3.2 servers, multi-mount browse, batch connect, online edit, settings, logs, viewport",
  );
} finally {
  await browser?.close();
  await server.close();
}
