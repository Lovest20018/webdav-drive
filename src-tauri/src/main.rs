#![windows_subsystem = "windows"]
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

type Reply = Result<Value, String>;
const TIMEOUT: &str = "后台响应超时，操作结果未知，请刷新确认";
const CLOSED: &str = "后台已退出，请重新启动 WebDAV Drive";

#[derive(Default)]
struct Pending {
    closed: bool,
    replies: HashMap<u64, mpsc::Sender<Reply>>,
}

impl Pending {
    fn deliver(&mut self, reply: Value) {
        // Late responses belong to expired requests. Never consume a newer waiter.
        if let Some(tx) = reply["requestId"]
            .as_u64()
            .and_then(|id| self.replies.remove(&id))
        {
            let _ = tx.send(match reply["error"].as_str() {
                Some(error) => Err(error.into()),
                None => Ok(reply),
            });
        }
    }

    fn close(&mut self) {
        self.closed = true;
        for (_, tx) in self.replies.drain() {
            let _ = tx.send(Err(CLOSED.into()));
        }
    }
}

struct Pipe {
    writer: mpsc::SyncSender<(Instant, Value)>,
    pending: Arc<Mutex<Pending>>,
}

impl Pipe {
    fn start() -> Self {
        let pending = Arc::new(Mutex::new(Pending::default()));
        let reader = pending.clone();
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let Ok(reply) = serde_json::from_str(&line) else {
                    break;
                };
                reader.lock().unwrap().deliver(reply);
            }
            reader.lock().unwrap().close();
        });

        let (writer, rx) = mpsc::sync_channel::<(Instant, Value)>(8);
        let state = pending.clone();
        std::thread::spawn(move || {
            let mut out = io::stdout().lock();
            for (deadline, payload) in rx {
                if Instant::now() >= deadline || state.lock().unwrap().closed {
                    continue;
                }
                if writeln!(out, "{payload}")
                    .and_then(|_| out.flush())
                    .is_err()
                {
                    state.lock().unwrap().close();
                    break;
                }
            }
        });
        Self { writer, pending }
    }

    fn exchange(&self, mut payload: Value, timeout: Duration) -> Reply {
        static SEQUENCE: AtomicU64 = AtomicU64::new(1);
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        payload
            .as_object_mut()
            .ok_or("请求格式无效")?
            .insert("requestId".into(), id.into());
        let deadline = Instant::now() + timeout;
        let (reply, response) = mpsc::channel();
        {
            let mut pending = self.pending.lock().unwrap();
            if pending.closed {
                return Err(CLOSED.into());
            }
            if pending.replies.len() >= 8 {
                return Err("后台忙，请稍后重试".into());
            }
            self.writer
                .try_send((deadline, payload))
                .map_err(|_| "后台忙，请稍后重试")?;
            pending.replies.insert(id, reply);
        }
        let result = response.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        self.pending.lock().unwrap().replies.remove(&id);
        result.unwrap_or_else(|_| Err(TIMEOUT.into()))
    }
}

#[tauri::command]
async fn request(payload: Value) -> Reply {
    static PIPE: OnceLock<Pipe> = OnceLock::new();
    tauri::async_runtime::spawn_blocking(move || {
        PIPE.get_or_init(Pipe::start)
            .exchange(payload, Duration::from_secs(25))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn timeout_does_not_replay_or_block_the_next_call() {
        let (writer, rx) = mpsc::sync_channel(8);
        let pending = Arc::new(Mutex::new(Pending::default()));
        let pipe = Pipe {
            writer,
            pending: pending.clone(),
        };
        assert_eq!(
            pipe.exchange(json!({"op":"save_server"}), Duration::from_millis(5)),
            Err(TIMEOUT.into())
        );
        let (_, expired) = rx.recv().unwrap();
        assert!(pending.lock().unwrap().replies.is_empty());
        let next =
            std::thread::spawn(move || pipe.exchange(json!({"op":"list"}), Duration::from_secs(2)));
        let (_, current) = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(current["op"], "list");
        pending.lock().unwrap().deliver(expired);
        pending.lock().unwrap().deliver(current.clone());
        assert_eq!(next.join().unwrap(), Ok(current));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn replies_can_arrive_out_of_order_and_eof_releases_waiters() {
        let mut pending = Pending::default();
        let (first, a) = mpsc::channel();
        let (second, b) = mpsc::channel();
        pending.replies.insert(1, first);
        pending.replies.insert(2, second);
        pending.deliver(json!({"requestId":2,"error":"busy"}));
        assert_eq!(b.try_recv().unwrap(), Err("busy".into()));
        pending.close();
        assert_eq!(a.try_recv().unwrap(), Err(CLOSED.into()));
    }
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
