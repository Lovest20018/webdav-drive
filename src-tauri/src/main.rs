#![windows_subsystem = "windows"]
use serde_json::Value;
use std::{
    io::{self, BufRead, Write},
    process::Command,
    sync::{mpsc, OnceLock},
    time::Duration,
};
type Reply = Result<Value, String>;
struct Request {
    payload: Value,
    reply: mpsc::Sender<Reply>,
    deadline: std::time::Instant,
}
static PIPE: OnceLock<mpsc::SyncSender<Request>> = OnceLock::new();
fn exchange(mut payload: Value) -> Reply {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(1);
    let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    payload
        .as_object_mut()
        .ok_or("请求格式无效")?
        .insert("requestId".into(), Value::from(id));
    let mut out = io::stdout().lock();
    writeln!(out, "{payload}")
        .and_then(|_| out.flush())
        .map_err(|_| "无法访问后台")?;
    drop(out);
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|_| "读取后台响应失败")?;
    let reply: Value =
        serde_json::from_str(&line).map_err(|_| "后台已退出，请重新启动 WebDAV Drive")?;
    if reply["requestId"] != id {
        return Err("后台响应不匹配，请重新打开管理窗口".into());
    }
    if let Some(e) = reply["error"].as_str() {
        return Err(e.into());
    }
    Ok(reply)
}
#[tauri::command]
async fn request(payload: Value) -> Reply {
    tauri::async_runtime::spawn_blocking(move || {
        let pipe = PIPE.get_or_init(|| {
            let (tx, rx) = mpsc::sync_channel::<Request>(1);
            std::thread::spawn(move || {
                for req in rx {
                    if std::time::Instant::now() < req.deadline {
                        let _ = req.reply.send(exchange(req.payload));
                    }
                }
            });
            tx
        });
        let (reply, response) = mpsc::channel();
        pipe.try_send(Request {
            payload,
            reply,
            deadline: std::time::Instant::now() + Duration::from_secs(20),
        })
        .map_err(|_| "后台忙，请稍后重试")?;
        response
            .recv_timeout(Duration::from_secs(25))
            .map_err(|_| "后台响应超时，操作结果未知，请刷新确认")?
    })
    .await
    .map_err(|e| e.to_string())?
}
fn main() {
    if !std::env::args().any(|a| a == "--child") {
        if let Ok(path) = std::env::current_exe() {
            let _ = Command::new(path.with_file_name("webdav-agent.exe")).spawn();
        }
        return;
    }
    tauri::Builder::default()
        .on_window_event(|_, event| {
            // The agent owns all saves and mounts. After the only window is
            // destroyed, a pending pipe read must not keep this UI alive.
            if matches!(event, tauri::WindowEvent::Destroyed) {
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(1500));
                    std::process::exit(0);
                });
            }
        })
        .invoke_handler(tauri::generate_handler![request])
        .run(tauri::generate_context!())
        .expect("WebDAV Drive");
}
