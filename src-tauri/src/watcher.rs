use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::parser::{parse_log_line_for_map, parse_screenshot_filename};
use crate::quest_progress::{
    apply_events_to_store, detect_session_mode_in_dir, find_latest_push_notification_log,
    load_quest_progress, parse_push_notification_events, save_quest_progress,
};
use crate::types::{AppSettings, WatcherErrorPayload, WatcherStatus};

pub struct WatcherManager {
    screenshot_watcher: Option<RecommendedWatcher>,
    log_watcher: Option<RecommendedWatcher>,
    log_poll_stop: Option<Arc<AtomicBool>>,
    pub status: WatcherStatus,
    pub settings: AppSettings,
}

impl WatcherManager {
    pub fn new(initial_settings: AppSettings) -> Self {
        Self {
            screenshot_watcher: None,
            log_watcher: None,
            log_poll_stop: None,
            status: WatcherStatus::default(),
            settings: initial_settings,
        }
    }

    pub fn restart(&mut self, app: &AppHandle, new_settings: AppSettings) -> WatcherStatus {
        // 先释放旧监听器并停止旧轮询线程
        self.screenshot_watcher = None;
        self.log_watcher = None;
        if let Some(stop) = self.log_poll_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        self.settings = new_settings.clone();
        self.status = WatcherStatus::default();

        // 1. 启动截图目录监听
        self.start_screenshot_watcher(app, &new_settings);

        // 2. 启动日志目录监听（若配置了路径且开启了自动切图）
        if new_settings.auto_switch_map_by_log && !new_settings.logs_dir.trim().is_empty() {
            self.start_log_watcher(app, &new_settings);
        }

        self.status.clone()
    }

    fn start_screenshot_watcher(&mut self, app: &AppHandle, settings: &AppSettings) {
        let dir_str = settings.screenshot_dir.trim();
        if dir_str.is_empty() {
            self.status.screenshot_watching = false;
            self.status.screenshot_error = Some("未配置截图目录".to_string());
            return;
        }

        let dir_path = PathBuf::from(dir_str);
        if !dir_path.is_dir() {
            self.status.screenshot_watching = false;
            self.status.screenshot_error = Some(format!("目录不存在: {dir_str}"));
            return;
        }

        let app_handle = app.clone();
        let auto_delete = settings.auto_delete_screenshot;
        let max_keep = settings.max_screenshots_keep;
        let last_file = Arc::new(Mutex::new(String::new()));

        let watcher_res = RecommendedWatcher::new(
            move |res: notify::Result<Event>| match res {
                Ok(event) => {
                    if !matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_)
                    ) {
                        return;
                    }
                    for path in event.paths {
                        handle_screenshot_path(
                            &app_handle,
                            &path,
                            auto_delete,
                            max_keep,
                            &last_file,
                        );
                    }
                }
                Err(e) => {
                    let _ = app_handle.emit(
                        "watcher-error",
                        WatcherErrorPayload {
                            target: "screenshot".to_string(),
                            message: format!("截图监听异常: {e}"),
                        },
                    );
                }
            },
            Config::default(),
        );

        match watcher_res {
            Ok(mut watcher) => {
                if let Err(e) = watcher.watch(&dir_path, RecursiveMode::NonRecursive) {
                    self.status.screenshot_watching = false;
                    self.status.screenshot_error = Some(format!("无法监听目录: {e}"));
                } else {
                    self.screenshot_watcher = Some(watcher);
                    self.status.screenshot_watching = true;
                    self.status.screenshot_error = None;
                }
            }
            Err(e) => {
                self.status.screenshot_watching = false;
                self.status.screenshot_error = Some(format!("初始化监听器失败: {e}"));
            }
        }
    }

    fn start_log_watcher(&mut self, app: &AppHandle, settings: &AppSettings) {
        let dir_path = PathBuf::from(settings.logs_dir.trim());
        if !dir_path.is_dir() {
            self.status.log_watching = false;
            self.status.log_error = Some(format!("日志目录不存在: {}", settings.logs_dir));
            return;
        }

        let app_handle = app.clone();
        let offsets: Arc<Mutex<HashMap<PathBuf, u64>>> = Arc::new(Mutex::new(HashMap::new()));
        let last_emitted: Arc<Mutex<Option<(String, Instant)>>> = Arc::new(Mutex::new(None));

        // 预先将已有 application 日志偏移定位到文件末尾，避免启动时回放历史战局；
        // 后续新建的 application 日志将从 0 字节完整读取，避免事件合并漏掉进图行。
        if let Ok(mut offset_map) = offsets.lock() {
            for p in collect_application_logs(&dir_path) {
                if let Ok(meta) = fs::metadata(&p) {
                    offset_map.insert(p, meta.len());
                }
            }
        }

        let offsets_watch = Arc::clone(&offsets);
        let last_emitted_watch = Arc::clone(&last_emitted);
        let watcher_res = RecommendedWatcher::new(
            move |res: notify::Result<Event>| {
                if let Ok(event) = res {
                    if !matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                        return;
                    }
                    for path in event.paths {
                        handle_log_path(&app_handle, &path, &offsets_watch, &last_emitted_watch);
                    }
                }
            },
            Config::default(),
        );

        match watcher_res {
            Ok(mut watcher) => {
                if let Err(e) = watcher.watch(&dir_path, RecursiveMode::Recursive) {
                    self.status.log_watching = false;
                    self.status.log_error = Some(format!("无法监听日志目录: {e}"));
                } else {
                    self.log_watcher = Some(watcher);
                    self.status.log_watching = true;
                    self.status.log_error = None;
                }
            }
            Err(e) => {
                self.status.log_watching = false;
                self.status.log_error = Some(format!("初始化日志监听器失败: {e}"));
            }
        }

        // Windows 下游戏长期打开日志文件追加写入时 ReadDirectoryChangesW 可能延迟派发 Modify，
        // 补充 1.5s 轻量轮询最新 application 日志及 push-notifications 任务进度日志作为兜底。
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop_flag);
        let poll_app = app.clone();
        let poll_dir = dir_path.clone();
        let poll_offsets = Arc::clone(&offsets);
        let poll_last = Arc::clone(&last_emitted);
        let mut pn_offsets: HashMap<PathBuf, u64> = HashMap::new();
        if let Some(latest_pn) = find_latest_push_notification_log(&dir_path) {
            if let Ok(meta) = fs::metadata(&latest_pn) {
                pn_offsets.insert(latest_pn, meta.len());
            }
        }
        thread::spawn(move || {
            while !stop_worker.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(1500));
                if stop_worker.load(Ordering::SeqCst) {
                    break;
                }
                if let Some(latest) = find_latest_application_log(&poll_dir) {
                    handle_log_path(&poll_app, &latest, &poll_offsets, &poll_last);
                }
                if let Some(latest_pn) = find_latest_push_notification_log(&poll_dir) {
                    handle_push_notification_path(&poll_app, &latest_pn, &mut pn_offsets);
                }
            }
        });
        self.log_poll_stop = Some(stop_flag);
        self.status.log_watching = true;
        if self.status.log_error.is_some() {
            self.status.log_error = None;
        }
    }
}

impl Drop for WatcherManager {
    fn drop(&mut self) {
        if let Some(stop) = self.log_poll_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }
}

fn handle_screenshot_path(
    app: &AppHandle,
    path: &Path,
    auto_delete: bool,
    max_keep: u32,
    last_file: &Arc<Mutex<String>>,
) {
    let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };

    if !filename.to_ascii_lowercase().ends_with(".png") {
        return;
    }

    let Some(payload) = parse_screenshot_filename(filename) else {
        return;
    };

    // 防止同一文件触发多次 Create/Modify 事件导致重复推送
    if let Ok(mut guard) = last_file.lock() {
        if *guard == filename {
            return;
        }
        *guard = filename.to_string();
    }

    let _ = app.emit("screenshot-coord", payload);

    if auto_delete {
        let path_owned = path.to_path_buf();
        thread::spawn(move || {
            // 等待游戏释放文件句柄后再安全清理
            thread::sleep(Duration::from_millis(250));
            if max_keep == 0 {
                let _ = fs::remove_file(path_owned);
                return;
            }
            if let Some(parent) = path_owned.parent() {
                cleanup_excess_screenshots(parent, max_keep as usize);
            }
        });
    }
}

fn cleanup_excess_screenshots(dir: &Path, max_keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let p = entry.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_str()?;
            parse_screenshot_filename(name)?;
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, p))
        })
        .collect();

    if files.len() <= max_keep {
        return;
    }

    // 按修改时间倒序排列，仅保留最新的 max_keep 张，删除其余旧截图
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old_path) in files.into_iter().skip(max_keep) {
        let _ = fs::remove_file(old_path);
    }
}

fn is_application_log(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".log") && lower.contains("application")
}

fn collect_application_logs(root: &Path) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return results;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            results.extend(collect_application_logs(&p));
        } else if is_application_log(&p) {
            results.push(p);
        }
    }
    results
}

fn find_latest_application_log(root: &Path) -> Option<PathBuf> {
    let logs = collect_application_logs(root);
    logs.into_iter()
        .filter_map(|p| {
            let modified = fs::metadata(&p).ok()?.modified().ok()?;
            Some((modified, p))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

fn handle_log_path(
    app: &AppHandle,
    path: &Path,
    offsets: &Arc<Mutex<HashMap<PathBuf, u64>>>,
    last_emitted: &Arc<Mutex<Option<(String, Instant)>>>,
) {
    // 仅解析 *application*.log，过滤 output / push-notifications / backend 等大厅噪音日志
    if !is_application_log(path) {
        return;
    }

    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let file_len = metadata.len();

    let mut offset_map = match offsets.lock() {
        Ok(m) => m,
        Err(_) => return,
    };

    // 新出现的 application 日志从 0 字节完整读取；已记录文件按增量读取
    let start_pos = match offset_map.get(path) {
        Some(&pos) if pos <= file_len => pos,
        Some(_) => 0,
        None => {
            offset_map.insert(path.to_path_buf(), 0);
            0
        }
    };

    if file_len <= start_pos {
        return;
    }

    let Ok(mut file) = File::open(path) else {
        return;
    };
    if file.seek(SeekFrom::Start(start_pos)).is_err() {
        return;
    }

    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut bytes_read = 0u64;

    while let Ok(n) = reader.read_line(&mut line) {
        if n == 0 {
            break;
        }
        bytes_read += n as u64;
        if let Some(detected) = parse_log_line_for_map(&line) {
            let should_emit = if let Ok(mut guard) = last_emitted.lock() {
                let now = Instant::now();
                let dup = matches!(
                    guard.as_ref(),
                    Some((prev_map, prev_at))
                        if prev_map == &detected.map_id && now.duration_since(*prev_at) < Duration::from_secs(30)
                );
                if dup {
                    false
                } else {
                    *guard = Some((detected.map_id.clone(), now));
                    true
                }
            } else {
                true
            };
            if should_emit {
                let _ = app.emit("map-detected", detected);
            }
        }
        line.clear();
    }

    offset_map.insert(path.to_path_buf(), start_pos + bytes_read);
}

fn handle_push_notification_path(
    app: &AppHandle,
    path: &Path,
    offsets: &mut HashMap<PathBuf, u64>,
) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let file_len = metadata.len();
    let start_pos = match offsets.get(path) {
        Some(&pos) if pos <= file_len => pos,
        Some(_) => 0,
        None => 0,
    };
    if file_len <= start_pos {
        return;
    }

    let Ok(mut file) = File::open(path) else {
        return;
    };
    if file.seek(SeekFrom::Start(start_pos)).is_err() {
        return;
    }

    let mut chunk = String::new();
    let Ok(bytes_read) = std::io::Read::read_to_string(&mut file, &mut chunk) else {
        return;
    };
    if bytes_read == 0 {
        return;
    }
    offsets.insert(path.to_path_buf(), start_pos + bytes_read as u64);

    let events = parse_push_notification_events(&chunk);
    if events.is_empty() {
        return;
    }

    let mode = path
        .parent()
        .map(detect_session_mode_in_dir)
        .unwrap_or("pvp");
    let mut store = load_quest_progress(app);
    if apply_events_to_store(&mut store, mode, &events) {
        if save_quest_progress(app, &store).is_ok() {
            let _ = app.emit("quest-progress-updated", &store);
        }
    }
}
