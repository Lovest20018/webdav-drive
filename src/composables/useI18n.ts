import { ref } from "vue";
import type { LanguageMode } from "../types";

export type Language = "en" | "zh-CN";

const STORAGE_KEY = "webdav-drive-language";
export const language = ref<Language>("en");

// The UI keeps its source copy in Simplified Chinese. This table is deliberately
// plain text so it also covers labels emitted by the backend and toast messages.
const EN: Record<string, string> = {
  "后台响应超时，操作结果未知，请刷新确认": "The agent timed out. Refresh to check whether the operation completed.",
  "后台已退出，请重新启动 WebDAV Drive": "The agent has stopped. Restart WebDAV Drive.",
  "后台忙，请稍后重试": "The agent is busy. Try again shortly.",
  "后台正在退出，请稍候": "The agent is shutting down. Please wait.",
  "请求格式无效": "Invalid request format.",
  "请等待当前操作完成": "Wait for the current operation to finish.",
  "服务器不存在，请刷新": "Server not found. Refresh the list.",
  "请等待该服务器当前挂载操作完成": "Wait for the current drive operation on this server to finish.",
  "目标盘符正在处理中，请稍候": "This drive is busy. Try again shortly.",
  "请填写密码，修改服务器地址或用户名时需重新输入": "Enter the password again after changing the server URL or username.",
  "盘符映射不存在，请刷新": "Drive mapping not found. Refresh the list.",
  "请先断开该驱动器": "Disconnect this drive first.",
  "已清理残留的开机启动项": "Removed the obsolete startup entry.",
  "自动连接需要先在编辑服务器中勾选「记住密码」": "Enable Remember password in the server editor before using auto-connect.",
  "正在处理，请稍候": "Operation in progress. Please wait.",
  "请输入密码": "Enter a password.",
  "服务器不存在": "Server not found.",
  "该服务器没有可操作的盘符映射": "This server has no available drive mappings.",
  "该服务器正在处理中，请稍候": "This server is busy. Try again shortly.",
  "WebClient 启动超时": "WebClient took too long to start.",
  "全局自动连接与断线恢复已关闭，请先开启": "Enable global auto-connect and recovery first.",
  "已触发恢复所有自动连接": "Requested recovery for all automatic connections.",
  "操作无效": "Invalid operation.",
  "请输入服务器地址": "Enter a server URL.",
  "请检查服务器与目录映射信息": "Check the server and folder mappings.",
  "缺少开关状态": "Missing toggle state.",
  "设置格式无效": "Invalid settings format.",
  "未找到配置目录": "Configuration folder not found.",
  "当前目录不支持自动清理界面缓存": "Automatic cache cleanup is unavailable for this folder.",
  "已安排在关闭管理窗口后清理 WebView2 磁盘缓存": "WebView2 disk cache will be cleared when the window closes.",
  "盘符映射不存在": "Drive mapping not found.",
  "盘符未连接": "Drive disconnected.",
  "状态检查间隔需在 15 至 3600 秒之间": "The status check interval must be 15 to 3600 seconds.",
  "重连基础间隔需在 3 至 120 秒之间": "The base retry interval must be 3 to 120 seconds.",
  "最大重试次数不能超过 10 次": "The retry limit cannot exceed 10.",
  "日志保留条数需在 50 至 1000 条之间": "Keep between 50 and 1000 log entries.",
  "共享目录包含无效字符或非法路径": "The shared folder contains invalid characters or an invalid path.",
  "请输入完整的 WebDAV 地址": "Enter the full WebDAV URL.",
  "仅支持不含账号、参数及片段的 HTTP(S) 地址": "Use an HTTP or HTTPS URL without credentials, query parameters or fragments.",
  "缺少服务器地址": "Missing server URL.",
  "请使用域名或 IPv4 地址": "Use a domain name or IPv4 address.",
  "路径编码无效": "Invalid path encoding.",
  "盘符无效": "Invalid drive letter.",
  "请填写有效的目录名称与路径": "Enter a valid folder name and path.",
  "自动连接需要先开启「记住密码」": "Enable Remember password before using auto-connect.",
  "服务器标识无效": "Invalid server ID.",
  "请填写服务器名称、地址和用户名": "Enter a server name, URL and username.",
  "请至少添加一个目录盘符映射": "Add at least one folder mapping.",
  "服务器标识重复": "Duplicate server ID.",
  "同一服务器端点请使用相同账号": "Use the same account for this server endpoint.",
  "无法打开默认浏览器": "Cannot open the default browser.",
  "密码为空": "The password is empty.",
  "凭据内容为空": "The saved credential is empty.",
  "凭据编码无效": "Invalid credential encoding.",
  "请输入有效密码": "Enter a valid password.",
  "密码过长，无法保存到 Windows 凭据管理器": "The password is too long for Windows Credential Manager.",
  "检测到符号链接或目录联接，已拒绝操作以保护数据安全": "Operation blocked because the path contains a symbolic link or junction.",
  "缓存路径包含符号链接或目录联接，已拒绝清理": "Cleanup blocked because the cache path contains a symbolic link or junction.",
  "检测到自定义 WebView2 数据目录（WEBVIEW2_USER_DATA_FOLDER），为防止误删已禁用自动清理": "Cache cleanup is disabled for custom WebView2 data folders (WEBVIEW2_USER_DATA_FOLDER).",
  "未找到 LOCALAPPDATA 目录": "LOCALAPPDATA folder not found.",
  "缓存根目录为符号链接或目录联接，已拒绝访问": "Access blocked because the cache root is a symbolic link or junction.",
  "WebView2 磁盘缓存已为空": "The WebView2 disk cache is already empty.",
  "缓存根目录为符号链接或目录联接，已拒绝清理": "Cleanup blocked because the cache root is a symbolic link or junction.",
  "请在更多操作中确认清理旧映射": "Confirm removal of the old mapping under More actions.",
  "盘符状态或目标已变化，取消断开": "The drive state or target changed. Disconnect canceled.",
  "驱动器正在使用，请关闭相关文件和窗口后重试": "Drive in use. Close open files and windows, then try again.",
  "映射仍存在，请刷新后检查 Windows 网络驱动器": "The mapping still exists. Refresh and check Windows network drives.",
  "WebClient 已禁用，请先启用该服务": "Enable the WebClient service first.",
  "当前为普通用户权限，无法直接拉起 WebClient 服务；若服务为手动模式，挂载盘符时 Windows 会尝试按需自动启动": "A standard user cannot start WebClient directly. Windows may start it on demand when you connect a drive.",
  "WebClient 已禁用，请先在 Windows「服务」中启用": "Enable WebClient in Windows Services first.",
  "盘符已被占用": "Drive letter already in use.",
  "需要密码": "Password required.",
  "Windows 保留了旧映射，请确认目标后清理": "Windows retained an old mapping. Verify the target before removing it.",
  "Windows 尚未确认映射，请刷新状态": "Windows has not confirmed this mapping. Refresh the status.",
  "地址错误": "Invalid URL.",
  "WebDAV XML 响应过于复杂，请手动输入目录路径": "The WebDAV response is too complex. Enter the folder path manually.",
  "WebDAV XML 响应不完整": "Incomplete WebDAV XML response.",
  "WebDAV XML 根元素后包含非法内容": "Unexpected content after the WebDAV XML root.",
  "WebDAV XML 注释未闭合": "Unclosed WebDAV XML comment.",
  "WebDAV XML CDATA 未闭合": "Unclosed WebDAV XML CDATA section.",
  "WebDAV XML 处理指令未闭合": "Unclosed WebDAV XML processing instruction.",
  "WebDAV XML 声明未闭合": "Unclosed WebDAV XML declaration.",
  "WebDAV XML 标签未闭合": "Unclosed WebDAV XML tag.",
  "WebDAV XML 闭合标签不匹配": "Mismatched WebDAV XML closing tag.",
  "WebDAV XML 闭合标签与开始标签不匹配": "Mismatched WebDAV XML tags.",
  "WebDAV XML 包含空标签": "Empty WebDAV XML tag.",
  "WebDAV XML 包含多个根元素": "Multiple WebDAV XML roots.",
  "服务器未返回有效的 WebDAV Multi-Status 响应": "The server did not return a valid WebDAV Multi-Status response.",
  "WebDAV XML 嵌套层级过深": "WebDAV XML nesting is too deep.",
  "服务器返回的 WebDAV XML 不完整或格式无效": "The server returned incomplete or invalid WebDAV XML.",
  "当前为 HTTP 明文地址，默认不自动发送已保存密码浏览目录；如确认处于可信内网，请勾选「允许 HTTP 凭据浏览」后重试": "Saved passwords are blocked over HTTP. Only on a trusted network, allow saved credentials over HTTP and try again.",
  "目录浏览超时，请检查网络连接或手动输入目录路径": "Folder browsing timed out. Check the network or enter a path manually.",
  "目录列表响应过大，请手动输入子目录路径": "Folder list too large. Enter a subfolder path manually.",
  "服务器需要登录，请先填写用户名和密码后再浏览目录": "Sign in with your username and password to browse folders.",
  "账号或密码错误，服务器拒绝访问（HTTP 401）": "Incorrect username or password (HTTP 401).",
  "当前账号无权浏览该目录（HTTP 403）": "This account cannot browse the folder (HTTP 403).",
  "目标目录不存在（HTTP 404）": "Folder not found (HTTP 404).",
  "该地址不支持 WebDAV 目录枚举（HTTP 405）": "This URL does not support WebDAV folder browsing (HTTP 405).",
  "当前未运行，可点击「尝试启动」检查或拉起服务": "WebClient is stopped. Select Try to start to check it.",
  "我的驱动器": "My Drives",
  "活动日志": "Activity Log",
  "设置": "Settings",
  "添加服务器": "Add server",
  "编辑服务器与映射": "Edit server and mappings",
  "添加 WebDAV 服务器": "Add WebDAV server",
  "连接你的第一台 WebDAV 服务器": "Connect your first WebDAV server",
  "一台服务器只需配置一次账号密码，": "Configure credentials once for each server,",
  "即可为多个共享文件夹分别分配独立 Windows 盘符。": "then map multiple remote folders to separate Windows drive letters.",
  "全部": "All",
  "已连接": "Connected",
  "未连接": "Offline",
  "需处理": "Issues",
  "自动连接": "Auto-connect",
  "自动(总关)": "Auto (off)",
  "搜索服务器或盘符": "Search servers or drives",
  "刷新状态": "Refresh status",
  "全部连接": "Connect all",
  "全部断开": "Disconnect all",
  "管理映射": "Mappings",
  "删除服务器": "Delete server",
  "连接": "Connect",
  "打开": "Open",
  "断开连接": "Disconnect",
  "清理旧映射": "Clean up old mapping",
  "移除盘符": "Remove drive",
  "移除此盘符": "Remove this drive",
  "更多操作": "More actions",
  "手动": "Manual",
  "已暂停自动": "Paused",
  "已暂停本次自动恢复，可点击「连接」或「立即恢复」": "Auto-recovery is paused. Connect manually or resume now.",
  "立即恢复": "Resume now",
  "没有匹配的驱动器": "No matching drives",
  "密码由 Windows 凭据管理器按服务器加密保管": "Passwords are encrypted per server by Windows Credential Manager",
  "连接信息": "Connection details",
  "服务器名称": "Server name",
  "用户名": "Username",
  "密码": "Password",
  "WebDAV 根地址": "WebDAV root URL",
  "测试地址": "Test URL",
  "记住密码（此服务器下所有目录共用）": "Remember password (shared by all folders on this server)",
  "目录与盘符映射": "Drive mappings",
  "浏览服务器目录": "Browse folders",
  "添加目录行": "Add mapping",
  "前往": "Go",
  "上级": "Up",
  "收起": "Collapse",
  "快捷起点：": "Quick paths: ",
  "正在通过 WebDAV 读取服务器目录…": "Reading folders through WebDAV…",
  "当前路径下没有子文件夹": "No subfolders at this path",
  "进入": "Enter",
  "显示名称": "Display name",
  "远程目录": "Remote folder",
  "盘符": "Drive",
  "自动": "Auto",
  "保存服务器": "Save server",
  "取消": "Cancel",
  "处理中…": "Working…",
  "外观与主题": "Appearance and theme",
  "适配 Windows 11 浅色与深色模式，切换即时生效": "Windows 11 light and dark modes, applied instantly",
  "界面主题": "Theme",
  "默认跟随 Windows 系统外观自动切换。": "Follow the Windows appearance by default.",
  "跟随系统": "System",
  "浅色": "Light",
  "深色": "Dark",
  "启动与托盘": "Startup and tray",
  "控制应用随 Windows 登录自动启动的行为": "Control startup when you sign in to Windows",
  "随 Windows 登录自动启动": "Start with Windows",
  "开机启动时静默驻留托盘": "Start minimized to the system tray",
  "自动连接与断线恢复": "Auto-connect and recovery",
  "启用全局自动连接与断线恢复": "Enable global auto-connect and recovery",
  "系统服务与日志": "System services and logs",
  "Windows WebClient 服务": "Windows WebClient service",
  "尝试启动": "Try to start",
  "重新检查": "Check again",
  "数据与缓存": "Data and cache",
  "打开目录": "Open folder",
  "清理界面缓存": "Clear UI cache",
  "已安排清理": "Cleanup scheduled",
  "关于与说明": "About and help",
  "GitHub 项目仓库": "GitHub repository",
  "访问 GitHub": "Open GitHub",
  "使用说明": "Usage",
  "暂无活动记录": "No activity yet",
  "复制日志": "Copy log",
  "已复制": "Copied",
  "清空日志": "Clear log",
  "关闭": "Close",
  "显示或隐藏密码": "Show or hide password",
  "最小化": "Minimize",
  "最大化": "Maximize",
  "还原": "Restore",
  "处理中": "Working",
  "盘符占用": "Drive occupied",
  "已断线": "Lost connection",
  "状态未知": "Unknown",
  "运行中": "Running",
  "未运行": "Stopped",
  "启动中": "Starting",
  "已禁用": "Disabled",
  "未安装": "Not installed",
  "未知": "Unknown",
  "选择": "Select",
  "请选择": "Select",
  "秒": "sec",
  "分钟": "min",
  "次": "retries",
  "条": "entries",
  "服务器文件不受影响。": "Server files are not affected.",
  "确认删除": "Delete",
  "确认移除": "Remove",
  "确认清理": "Clean up",
  "语言": "Language",
  "简体中文": "Simplified Chinese",
  "英文": "English",
  "后台运行中": "Agent running",
  "后台连接中断": "Background connection interrupted",
  "当前未运行（按需启动模式），挂载时 Windows 会尝试自动拉起": "Stopped (on-demand mode). Windows will try to start it when mounting.",
  "WebClient 服务运行正常，可挂载 WebDAV 驱动器": "WebClient is running and ready to mount WebDAV drives",
  "设置已开启开机自启，但 Windows 启动项未注册。": "Start with Windows is enabled, but the Windows startup entry is missing.",
  "检测到残留的 Windows 启动项（设置当前为关闭）。": "A leftover Windows startup entry was found while the setting is disabled.",
  "当前注册的启动路径与运行位置不一致，可点击右侧同步路径。": "The registered startup path differs from the current location. Sync the path to fix it.",
  "当前开机启动参数与「静默驻留托盘」设置不一致，可点击右侧同步启动项。": "Startup parameters differ from the tray setting. Sync the startup entry to fix it.",
  "修复启动项": "Repair startup entry",
  "清理启动项": "Remove startup entry",
  "同步路径": "Sync path",
  "同步启动项": "Sync startup entry",
  "已刷新系统状态": "System status refreshed",
  "已刷新盘符状态": "Drive status refreshed",
  "没有剩余可用盘符": "No available drive letters remain",
  "自动连接需先在「编辑服务器」中勾选记住密码": "Auto-connect requires Remember password in the server editor",
  "请先填写 WebDAV 根地址": "Enter a WebDAV root URL first",
  "操作失败": "Operation failed",
  "登录后自动连接并断线恢复": "Auto-connect and recover after sign-in",
  "需先勾选记住密码": "Remember password first",
  "连接全部驱动器": "Connect all drives",
  "连接驱动器": "Connect drive",
  "移除盘符映射": "Remove drive mapping",
  "将移除该服务器及其全部目录映射和已保存的密码，服务器文件不受影响。": "This removes the server, all its folder mappings, and its saved password. Server files are not affected.",
  "将移除该盘符映射（若为该服务器最后一个盘符，将同时删除服务器与保存的密码），服务器文件不受影响。": "This removes the drive mapping. If it is the last mapping, the server and saved password are removed too. Server files are not affected.",
  "将从 Windows 删除这个盘符记住的旧映射，不会删除服务器文件。": "This removes the old remembered mapping from Windows. Server files are not affected.",
  "请输入该服务器的登录密码：": "Enter the login password for this server:",
  "网络波动后的指数退避重连": "exponential-backoff recovery after network changes",
  "按需启动模式": "on-demand mode",
  "活动记录": "activity records",
  "设置状态未能与后台同步，请点击右上角刷新按钮确认最新配置后再修改。": "Settings could not be synchronized with the background service. Refresh and confirm the latest values before editing.",
  "系统诊断刷新失败，下方可能显示上次缓存状态。": "System diagnostics could not be refreshed. The values below may be cached.",
  "注册当前用户启动项，开机后后台自动运行并按规则连接驱动器。": "Register a startup entry for this user. The background service will connect drives according to your rules.",
  "开启后随系统登录时仅在系统托盘静默运行，不自动弹出管理窗口。": "Start quietly in the system tray after sign-in without opening the management window.",
  "统一管理后台状态巡检及网络波动后的指数退避重连": "Manage background status checks and exponential-backoff recovery after network changes",
  "关闭后，所有驱动器均暂停后台自动挂载和断线重试，仅保留手动连接。": "When disabled, automatic mounting and retry are paused for all drives. Manual connections remain available.",
  "映射状态巡检间隔": "Mapping status check interval",
  "有自动连接驱动器时，后台定期核对 Windows 盘符状态。": "The background service periodically checks Windows drive status when auto-connect is enabled.",
  "断线重试基础间隔": "Base retry interval",
  "临时网络故障按 3 倍指数退避重试，单次等待最长 10 分钟。": "Temporary network failures use 3x exponential backoff, with a maximum wait of 10 minutes.",
  "单次断线最大重试次数": "Maximum retries per outage",
  "达到上限后暂停重试，直到网络变化、系统唤醒或手动恢复。": "Retries pause at this limit until the network changes, the system wakes, or you resume them manually.",
  "检查 Windows WebClient 服务状态及活动日志保留策略": "Check the Windows WebClient service and activity-log retention",
  "仅保留在当前后台进程内存中，退出后台后自动清空。": "Kept only in the current background process memory and cleared when it exits.",
  "独立管理 3.x 配置目录与 WebView2 磁盘缓存": "Manage the 3.x configuration folder and WebView2 disk cache",
  "配置与数据目录": "Configuration and data folder",
  "加载中…": "Loading…",
  "WebView2 磁盘缓存": "WebView2 disk cache",
  "当前目录不支持自动清理界面缓存。": "This folder does not support automatic UI-cache cleanup.",
  "仅清理磁盘与着色器缓存目录，关闭管理窗口后由后台安全执行，不影响驱动器映射。": "Only disk and shader caches are removed. The background service runs this after the window closes without affecting mappings.",
  "项目仓库、架构特点与使用注意事项": "Project repository, architecture, and usage notes",
  "轻量级 Windows WebDAV 网络驱动器客户端，采用 Rust 原生托盘后台 + 按需启动的 Tauri 2 / Vue 3 管理界面，基于 GPL-3.0-only 协议开源。": "A lightweight Windows WebDAV drive client with a native Rust tray agent and an on-demand Tauri 2 / Vue 3 management window, released under GNU GPL version 3 only.",
  "单台 WebDAV 服务器只需配置一次地址与账号密码，即可为多个子目录分别分配不同 Windows 盘符，并支持通过「浏览服务器目录」直接勾选映射。": "Configure a WebDAV server once, then assign different Windows drive letters to multiple folders by selecting them in Browse server folders.",
  "基于 Windows 原生 WebClient 服务与 WNet 网络盘映射，文件传输由系统直接处理；关闭窗口后界面进程完全退出，仅保留低占用后台驻留托盘。": "Windows WebClient and WNet handle drive mapping and file transfer. The UI exits completely when closed while the low-resource tray agent remains running.",
  "账号密码由 Windows 凭据管理器加密保存，本地配置文件仅记录服务器与映射参数，不存储明文密码；请以普通用户身份运行，确保盘符与资源管理器处于同一会话。": "Credentials are encrypted by Windows Credential Manager. Local configuration stores server and mapping parameters only. Run as a normal user so drives appear in the same Explorer session.",
  "密码由 Windows 凭据管理器保管，关闭窗口仅退出界面，后台继续驻留托盘": "Windows Credential Manager stores passwords. The tray agent stays active when you close this window.",
  "配置一次服务器凭据，可为多个远程目录分别分配独立盘符": "Configure server credentials once and assign separate drive letters to multiple remote folders",
  "允许在当前 HTTP 明文地址下发送已保存凭据浏览目录（仅限可信内网）": "Allow saved credentials over this unencrypted HTTP URL for folder browsing (trusted networks only)",
  "HTTP 不加密传输，建议使用 HTTPS。": "HTTP traffic is unencrypted. HTTPS is recommended.",
  "已连接盘符在线，断开后可修改密码": "Disconnect drives to change the password",
  "不保存，仅用于本次浏览目录（可留空）": "Optional, used only for browsing",
  "留空沿用已保存密码": "Leave blank to use the saved password",
  "输入服务器密码": "Enter server password",
  "目录数量较多，仅显示前 500 项，也可直接在下方手动输入路径。": "There are many folders. Only the first 500 are shown. You can also enter a path manually below.",
  "已连接的盘符已锁定路径、盘符和服务器登录信息，你仍可直接新增其他目录映射，或修改名称与自动连接。": "Connected drives lock their path, drive letter, and server credentials. You can still add mappings or change their name and auto-connect setting.",
  "提示：如需重启电脑后自动挂载，请在「设置」中开启「随 Windows 登录自动启动」。": "Tip: To mount drives after reboot, enable Start with Windows in Settings.",
  "已启用单盘自动连接，但全局总开关已关闭（点击切换）": "Global auto-connect is off. Click to toggle this drive.",
  "自动恢复已暂停，点击可关闭自动连接或点击上方立即恢复": "Auto-recovery is paused. Disable auto-connect or click Resume now.",
  "已启用自动连接与断线恢复（点击关闭）": "Auto-connect and recovery are enabled (click to disable)",
  "仅手动连接（点击开启自动连接）": "Manual connection only (click to enable auto-connect)",
  "开机自启未开启，去设置": "Enable startup in Settings",
  "正在检测系统服务状态…": "Checking system service status…",
  "活动日志保留条数": "Activity-log retention",
  "例如，团队文件库": "For example, Team files",
  "输入服务器账号": "Enter server username",
  "输入密码": "Enter password",
  "显示名称，如 设计资料": "e.g. Design",
  "/子目录路径": "/folder",
  "或 /dav": "or /dav",
  "正在启动": "Starting",
  "浅色模式": "Light",
  "深色模式": "Dark",
  "主导航": "Main navigation",
  "切换外观主题": "Switch theme",
  "最小化窗口": "Minimize window",
  "还原窗口": "Restore window",
  "最大化窗口": "Maximize window",
  "关闭窗口": "Close window",
  "关闭窗口（后台继续驻留托盘）": "Close window and keep the tray agent running",
  "状态筛选": "Filter by status",
  "控制所有已启用自动连接盘符的后台自动挂载与断线重试": "Control automatic connections and retries for all enabled drives",
  "自动连接总开关": "Auto-connect for all drives",
  "搜索驱动器": "Search drives",
  "每次输密": "Ask each time",
  "重试": "Retry",
  "部分自动连接盘符尚未在线或已暂停恢复": "Some drives are offline or paused",
  "浏览起点目录": "Starting folder",
  "/ 或 /dav": "/ or /dav",
  "刷新目录": "Refresh folder",
  "刷新": "Refresh",
  "收起目录浏览": "Close folder browser",
  "目录显示名称": "Folder display name",
  "子目录路径": "Subfolder path",
  "分配盘符": "Drive letter",
  "移除此映射行": "Remove mapping",
  "管理窗口和托盘菜单使用同一种语言": "The window and tray menu use the same language",
  "显示语言": "Display language",
  "切换后立即生效。": "Changes take effect immediately.",
  "30 秒": "30 seconds",
  "1 分钟（推荐）": "1 min (recommended)",
  "2 分钟": "2 minutes",
  "5 分钟": "5 minutes",
  "5 秒（推荐）": "5 sec (recommended)",
  "10 秒": "10 seconds",
  "15 秒": "15 seconds",
  "不自动重试": "No retries",
  "3 次": "3 retries",
  "5 次（推荐）": "5 retries (recommended)",
  "8 次": "8 retries",
  "120 条（默认）": "120 entries (default)",
  "300 条": "300 entries",
  "500 条": "500 entries",
  "WebDAV 服务可用 · 207": "WebDAV available · 207",
  "服务器可达，需登录 · 401": "Sign-in required · 401",
  "服务器可达 · 200，挂载时确认 WebDAV 支持": "Server reachable · 200. Check WebDAV support when connecting.",
  "设置已保存": "Settings saved",
  "设置已更新，请刷新后重试": "Settings changed. Refresh and try again.",
  "已删除服务器": "Server deleted",
  "活动日志已清空": "Activity log cleared",
  "开机启动项已同步为当前程序路径": "Startup path updated",
  "已安排清理，关闭管理窗口后将自动清理磁盘缓存": "Disk cache will be cleared when you close the window",
  "正在恢复所有自动连接": "Resuming automatic connections",
  "WebClient 服务正在启动中…": "WebClient is starting…",
  "WebClient 服务正在停止…": "WebClient is stopping…",
  "WebClient 服务已禁用，请先在 Windows「服务」中改为手动或自动": "Set WebClient to Manual or Automatic in Windows Services.",
  "WebClient 服务处于过渡状态": "WebClient is changing state.",
  "当前系统未安装 WebClient 服务（部分服务器版 Windows 需先安装桌面体验功能）": "WebClient is missing. Some Windows Server editions require Desktop Experience.",
  "未找到已保存的密码，请编辑服务器重新保存": "No saved password found. Edit the server to save it again."
};

const ERROR_PREFIXES: Record<string, string> = {
  "读取 Windows 凭据失败：": "Cannot read Windows credentials",
  "无法读取 Windows 启动项：": "Cannot read Windows startup entries",
  "无法读取 WebDAVDrive3 启动项：": "Cannot read the WebDAV Drive startup entry",
  "读取当前开机启动项失败：": "Cannot read the current startup entry",
  "更新开机启动项失败：": "Cannot update the startup entry",
  "同步开机启动项失败：": "Cannot sync the startup entry",
  "保存设置失败：": "Cannot save settings",
  "无法创建后台连接线程：": "Cannot start a connection worker",
  "无法创建后台批量线程：": "Cannot start a batch worker",
  "WebClient 检查：": "WebClient check",
  "WebClient 启动未完成：": "WebClient did not start",
  "无法访问服务管理器：": "Cannot access Service Manager",
  "无法检查 WebClient 服务：": "Cannot inspect WebClient",
  "无法读取 WebClient 状态：": "Cannot read WebClient status",
  "无法访问 WebClient 服务，": "Cannot access WebClient",
  "WebView2 缓存清理失败：": "WebView2 cleanup failed",
};

function readLanguage(): LanguageMode {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "en" || saved === "zh-CN") return saved;
  } catch {
    // The native preference remains available without WebView storage.
  }
  return "system";
}

// Used for the first paint and to migrate manual choices from older releases.
export const initialLanguage = readLanguage();
let systemLanguage: Language = /^zh(?:-|$)/i.test(navigator.language) ? "zh-CN" : "en";

export function initI18n() {
  setLanguage(initialLanguage);
}

export function setLanguage(mode: LanguageMode, windowsLanguage?: Language) {
  if (windowsLanguage === "en" || windowsLanguage === "zh-CN") {
    systemLanguage = windowsLanguage;
  }
  language.value = mode === "system" ? systemLanguage : mode;
  document.documentElement.lang = language.value;
  try {
    if (mode !== readLanguage()) localStorage.setItem(STORAGE_KEY, mode);
  } catch {
    // The tray agent persists the choice in settings.json.
  }
}

// Only resolve application messages. Vue renders user data verbatim.
export function t(text: string): string {
  if (language.value !== "en") return text;
  if (Object.hasOwn(EN, text)) return EN[text];
  for (const [prefix, label] of Object.entries(ERROR_PREFIXES)) {
    if (text.startsWith(prefix)) {
      const detail = text.slice(prefix.length);
      return label + " · " + t(detail);
    }
  }
  const osError = text.match(/\(os error (\d+)\)$/);
  if (osError && /\p{Script=Han}/u.test(text) && !text.includes("；且")) {
    return "Windows error " + osError[1];
  }
  return text
    .replace(/^([A-Z]: .+) · 已开启自动连接$/, "$1 · Auto-connect enabled")
    .replace(/^([A-Z]: .+) · 已关闭自动连接$/, "$1 · Auto-connect disabled")
    .replace(/^请先断开 ([A-Z]):（(.+)）后再修改服务器登录凭据或该目录映射$/, "Disconnect $1: ($2) before changing credentials or this mapping.")
    .replace(/^请先断开 ([A-Z]):（(.+)）后再删除服务器$/, "Disconnect $1: ($2) before deleting the server.")
    .replace(/^盘符 ([A-Z]): 已在使用，请选择其他盘符$/, "$1: is in use. Choose a different drive letter.")
    .replace(/^服务器名称「(.+)」已使用$/, "Server name “$1” is already in use.")
    .replace(/^([A-Z]): 已分配给「(.+)」$/, "$1: is already assigned to “$2”.")
    .replace(/^同服务器账号凭据认证失败，已跳过（(.+)）$/, (_, e) => "Skipped after authentication failed on this server · " + t(e))
    .replace(/^(.+)，旧?凭据清理失败 (.+)$/, (_, msg, e) => t(msg) + ". Credential cleanup failed · " + t(e))
    .replace(/^(.+)，新凭据回滚失败：(.+)$/, (_, msg, e) => t(msg) + ". Credential rollback failed · " + t(e))
    .replace(/^(.+)；且开机启动项回滚失败：(.+)$/, (_, msg, e) => t(msg) + ". Startup rollback failed · " + t(e))
    .replace(/^地址发生重定向（HTTP (\d+)），请检查 HTTPS 或目录前缀$/, "Redirected (HTTP $1). Check HTTPS and the folder prefix.")
    .replace(/^浏览目录失败（HTTP (\d+)）$/, "Could not browse folders (HTTP $1).")
    .replace(/^无法读取路径属性（(.+)）：(.+)$/, (_, path, e) => "Cannot read attributes for " + path + " · " + t(e))
    .replace(/^无法访问目录（(.+)）：(.+)$/, (_, path, e) => "Cannot access " + path + " · " + t(e))
    .replace(/^已清理部分 WebView2 磁盘缓存（文件数较多，释放约 ([\d.]+) MB，可再次清理）$/, "Freed about $1 MB of WebView2 cache. Run cleanup again to continue.")
    .replace(/^已清理部分 WebView2 磁盘缓存（释放约 ([\d.]+) MB，仍有 (\d+) 项占用或读取受限）$/, "Freed about $1 MB of WebView2 cache. $2 items were busy or inaccessible.")
    .replace(/^已清理部分 WebView2 磁盘缓存（释放约 ([\d.]+) MB，仍有残留缓存待下次清理）$/, "Freed about $1 MB of WebView2 cache. Some files remain.")
    .replace(/^已清理 WebView2 磁盘缓存（释放约 ([\d.]+) MB）$/, "Cleared WebView2 cache and freed about $1 MB.")
    .replace(/^已执行 WebView2 磁盘缓存清理，但无法复核剩余大小（(.+)）$/, (_, e) => "Cannot verify remaining cache size after cleanup · " + t(e))
    .replace(/^已自动从 3\.1\.x 配置合并迁移 (\d+) 台服务器（共 (\d+) 个盘符映射，旧版配置与凭据已保留备份）/, "Migrated $1 servers and $2 mappings from 3.1.x. Previous settings and credentials were retained.")
    .replace(/；注意：「(.+?)」下旧连接保存了不同密码，请在编辑服务器时重新填写统一密码/, " Conflicting passwords for “$1”. Enter a single password in the server editor.")
    .replace(/；注意：「(.+?)」的旧凭据读取受限，请在编辑服务器时重新填写密码/, " Cannot read credentials for “$1”. Re-enter the password.")
    .replace(/；另有 (\d+) 台未找到旧凭据，连接前请在编辑服务器时重新填写密码$/, " Missing credentials for $1 servers. Re-enter the passwords before connecting.")
    .replace(/^服务器「(.+)」配置已更新$/, "Updated server “$1”")
    .replace(/^已添加服务器「(.+)」（(\d+) 个盘符映射）$/, "Added server “$1” · $2 mapped")
    .replace(/^已删除服务器「(.+)」$/, "Deleted server “$1”")
    .replace(/^已移除映射 ([A-Z]):（(.+)）$/, "Removed $1: ($2)")
    .replace(/^PROPFIND 返回 HTTP (\d+)$/, "PROPFIND returned HTTP $1")
    .replace(/^地址发生重定向（(\d+)），请检查 HTTPS 和目录路径$/, "Redirected ($1). Check HTTPS and the folder path.");
}
