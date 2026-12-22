#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const TIMEOUT: Duration = Duration::from_millis(1000);
const INTERVAL: Duration = Duration::from_secs(2);
const MAX_FAILURES: u32 = 3;

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Status { Running, Stopped }

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    port: u16,
    url: String,
    status: Status,
    window_open: bool,
    last_checked_at: String,
    consecutive_failures: u32,
}

#[derive(Default)]
struct Ports {
    map: BTreeMap<u16, Item>,
    /// 再スキャンのたびに増やし、古い監視結果を捨てる
    generation: u64,
}

struct AppState {
    ports: Mutex<Ports>,
    scanning: AtomicBool,
    client: reqwest::Client,
}

fn label(port: u16) -> String { format!("port-view-{port}") }
fn now() -> String { chrono::Utc::now().to_rfc3339() }

/// ステータスコードを問わず(401/404/500、リダイレクト含む)応答があれば稼働中
async fn probe(client: &reqwest::Client, port: u16) -> Option<String> {
    for host in ["127.0.0.1", "localhost"] {
        let url = format!("http://{host}:{port}");
        if client.get(&url).send().await.is_ok() {
            return Some(url);
        }
    }
    None
}

async fn probe_all(client: &reqwest::Client, ports: &[u16]) -> Vec<(u16, Option<String>)> {
    futures::future::join_all(ports.iter().map(|&p| async move { (p, probe(client, p).await) })).await
}

fn snapshot(app: &AppHandle, closed: Option<&str>) -> Vec<Item> {
    let mut items: Vec<Item> = app.state::<AppState>().ports.lock().unwrap().map.values().cloned().collect();
    for item in &mut items {
        let l = label(item.port);
        item.window_open = closed != Some(l.as_str()) && app.get_webview_window(&l).is_some();
    }
    items
}

fn notify(app: &AppHandle, closed: Option<&str>) {
    let _ = app.emit("state", snapshot(app, closed));
}

fn close_view(app: &AppHandle, port: u16) {
    if let Some(w) = app.get_webview_window(&label(port)) {
        let _ = w.destroy();
    }
}

#[tauri::command]
fn get_state(app: AppHandle) -> Vec<Item> { snapshot(&app, None) }

#[tauri::command]
async fn scan(app: AppHandle, state: State<'_, AppState>, mut ports: Vec<u16>) -> Result<Vec<Item>, String> {
    if state.scanning.swap(true, Ordering::SeqCst) {
        return Err("スキャンを実行中です".into());
    }
    ports.retain(|&p| p != 0);
    ports.sort_unstable();
    ports.dedup();
    let results = probe_all(&state.client, &ports).await;

    let removed: Vec<u16> = {
        let mut s = state.ports.lock().unwrap();
        let mut old = std::mem::take(&mut s.map);
        s.generation += 1;
        for (port, url) in results {
            let prev = old.remove(&port);
            let item = match (url, prev) {
                (Some(url), _) => Item { port, url, status: Status::Running, window_open: false, last_checked_at: now(), consecutive_failures: 0 },
                // 監視中・停止済みの行は残す(停止の確定は監視ループが行う)
                (None, Some(prev)) => prev,
                (None, None) => continue,
            };
            s.map.insert(port, item);
        }
        old.into_keys().collect()
    };
    removed.into_iter().for_each(|p| close_view(&app, p));
    state.scanning.store(false, Ordering::SeqCst);
    notify(&app, None);
    Ok(snapshot(&app, None))
}

// Windows のデッドロックを避けるため、ウィンドウ生成は async コマンドで行う
#[tauri::command]
async fn open_windows(app: AppHandle, state: State<'_, AppState>, ports: Vec<u16>) -> Result<(), String> {
    let targets: Vec<(u16, String)> = {
        let s = state.ports.lock().unwrap();
        ports.iter()
            .filter_map(|p| s.map.get(p))
            .filter(|i| i.status == Status::Running)
            .map(|i| (i.port, i.url.clone()))
            .collect()
    };
    let mut errors = Vec::new();
    for (port, url) in targets {
        let result = if let Some(w) = app.get_webview_window(&label(port)) {
            w.unminimize().and_then(|_| w.show()).and_then(|_| w.set_focus()).map_err(|e| e.to_string())
        } else {
            url.parse().map_err(|_| "URL が不正です".to_string()).and_then(|u| {
                WebviewWindowBuilder::new(&app, label(port), WebviewUrl::External(u))
                    .title(format!("localhost:{port}"))
                    .inner_size(393.0, 852.0)
                    .build()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })
        };
        if let Err(e) = result {
            errors.push(format!("{port}: {e}"));
        }
    }
    notify(&app, None);
    if errors.is_empty() { Ok(()) } else { Err(errors.join(" / ")) }
}

async fn monitor(app: AppHandle) {
    loop {
        tokio::time::sleep(INTERVAL).await;
        let state = app.state::<AppState>();
        let (generation, running) = {
            let s = state.ports.lock().unwrap();
            let running: Vec<u16> = s.map.values().filter(|i| i.status == Status::Running).map(|i| i.port).collect();
            (s.generation, running)
        };
        if running.is_empty() { continue; }
        let results = probe_all(&state.client, &running).await;

        let mut stopped = Vec::new();
        {
            let mut s = state.ports.lock().unwrap();
            if s.generation != generation { continue; }
            for (port, url) in results {
                let Some(item) = s.map.get_mut(&port) else { continue };
                item.last_checked_at = now();
                if url.is_some() {
                    item.consecutive_failures = 0;
                } else {
                    item.consecutive_failures += 1;
                    if item.consecutive_failures >= MAX_FAILURES {
                        item.status = Status::Stopped;
                        stopped.push(port);
                    }
                }
            }
        }
        stopped.into_iter().for_each(|p| close_view(&app, p));
        notify(&app, None);
    }
}

fn main() {
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .expect("HTTP client");

    tauri::Builder::default()
        .manage(AppState { ports: Default::default(), scanning: AtomicBool::new(false), client })
        .setup(|app| {
            tauri::async_runtime::spawn(monitor(app.handle().clone()));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    window.app_handle().exit(0); // 別ウィンドウと監視タスクもまとめて終了
                } else {
                    notify(window.app_handle(), Some(window.label()));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![get_state, scan, open_windows])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
