use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const PROGRESS_FILE: &str = "quest-progress.json";
const DEFAULT_SEASON_ID: &str = "6ae4930d8814ccf1cd045e5b";
const DEFAULT_SEASON_START_SEC: u64 = 1791204695; // 2026-10-05T12:51:35Z

pub const PROGRESS_MODES: &[&str] = &["pvp", "pve", "pvps"];

pub fn normalize_progress_mode(mode: &str) -> &'static str {
    match mode.trim().to_ascii_lowercase().as_str() {
        "pve" => "pve",
        "pvps" | "pvp-season" | "season" => "pvps",
        _ => "pvp",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModeQuestProgress {
    #[serde(default)]
    pub auto_completed: BTreeSet<String>,
    #[serde(default)]
    pub auto_accepted: BTreeSet<String>,
    #[serde(default)]
    pub manual_completed: BTreeSet<String>,
    #[serde(default)]
    pub manual_uncompleted: BTreeSet<String>,
    #[serde(default)]
    pub dismissed_inferred: BTreeSet<String>,
    #[serde(default)]
    pub season_id: Option<String>,
    #[serde(default)]
    pub last_scanned_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestProgressStore {
    pub active_mode: String,
    pub season_id: String,
    pub season_start_sec: u64,
    pub modes: BTreeMap<String, ModeQuestProgress>,
    pub last_scanned_at: u64,
}

impl Default for QuestProgressStore {
    fn default() -> Self {
        let mut modes = BTreeMap::new();
        for &m in PROGRESS_MODES {
            let mut mp = ModeQuestProgress::default();
            if m == "pvps" {
                mp.season_id = Some(DEFAULT_SEASON_ID.to_string());
            }
            modes.insert(m.to_string(), mp);
        }
        Self {
            active_mode: "pvps".to_string(),
            season_id: DEFAULT_SEASON_ID.to_string(),
            season_start_sec: DEFAULT_SEASON_START_SEC,
            modes,
            last_scanned_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonAndPrereqsPayload {
    pub season_id: String,
    pub season_start_sec: u64,
    pub prereqs: BTreeMap<String, Vec<String>>,
    pub store: QuestProgressStore,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanQuestLogsResult {
    pub store: QuestProgressStore,
    pub mode: String,
    pub scanned_files: usize,
    pub skipped_files: usize,
    pub parsed_events: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestEventKind {
    Completed,
    Accepted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestLogEvent {
    pub task_id: String,
    pub kind: QuestEventKind,
    pub dt_sec: Option<u64>,
}

fn progress_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录: {e}"))?;
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    }
    Ok(dir.join(PROGRESS_FILE))
}

fn ensure_modes(store: &mut QuestProgressStore) {
    for &m in PROGRESS_MODES {
        store.modes.entry(m.to_string()).or_default();
    }
    store.active_mode = normalize_progress_mode(&store.active_mode).to_string();
    if store.season_id.trim().is_empty() {
        store.season_id = DEFAULT_SEASON_ID.to_string();
    }
    if store.season_start_sec == 0 {
        store.season_start_sec = DEFAULT_SEASON_START_SEC;
    }
}

pub fn load_quest_progress(app: &AppHandle) -> QuestProgressStore {
    let Ok(path) = progress_file_path(app) else {
        return QuestProgressStore::default();
    };
    if let Ok(content) = fs::read_to_string(path) {
        if let Ok(mut parsed) = serde_json::from_str::<QuestProgressStore>(&content) {
            ensure_modes(&mut parsed);
            return parsed;
        }
    }
    QuestProgressStore::default()
}

pub fn save_quest_progress(app: &AppHandle, store: &QuestProgressStore) -> Result<(), String> {
    let path = progress_file_path(app)?;
    let json =
        serde_json::to_string_pretty(store).map_err(|e| format!("序列化任务进度失败: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("写入任务进度失败: {e}"))?;
    Ok(())
}

fn dt_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""dt"\s*:\s*(\d{9,12})"#).expect("dt regex must compile"))
}

fn template_id_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#""templateId"\s*:\s*"([a-f0-9]{24})\s+(successMessageText|description|failMessageText)\b"#,
        )
        .expect("templateId regex must compile")
    })
}

/// 从 push-notifications 日志流式逐行解析任务事件（completed / accepted / failed）及时间戳 dt
pub fn parse_push_notification_reader<R: BufRead>(reader: R) -> Result<Vec<QuestLogEvent>, std::io::Error> {
    let mut events = Vec::new();
    let mut last_dt: Option<u64> = None;

    for line_res in reader.lines() {
        let line = line_res?;
        if let Some(caps) = dt_regex().captures(&line) {
            last_dt = caps.get(1).and_then(|m| m.as_str().parse::<u64>().ok());
        }
        if let Some(caps) = template_id_regex().captures(&line) {
            let task_id = caps[1].to_ascii_lowercase();
            let kind = match &caps[2] {
                "successMessageText" => QuestEventKind::Completed,
                "description" => QuestEventKind::Accepted,
                _ => QuestEventKind::Failed,
            };
            events.push(QuestLogEvent {
                task_id,
                kind,
                dt_sec: last_dt,
            });
        }
    }

    Ok(events)
}

/// 从 push-notifications 日志文本中解析任务事件（completed / accepted / failed）及时间戳 dt
pub fn parse_push_notification_events(content: &str) -> Vec<QuestLogEvent> {
    parse_push_notification_reader(BufReader::new(content.as_bytes())).unwrap_or_default()
}

/// 根据同目录下 backend_*.log 的请求域名判断会话服别：pve / pvps / pvp
pub fn detect_session_mode_from_backend(backend_text: &str) -> &'static str {
    let lower = backend_text.to_ascii_lowercase();
    if lower.contains("gw-pve.") || lower.contains("gw-pve-") {
        "pve"
    } else if lower.contains("gw-pvp-season.") || lower.contains("gw-pvp-season-") {
        "pvps"
    } else {
        "pvp"
    }
}

pub fn detect_session_mode_in_dir(session_dir: &Path) -> &'static str {
    let Ok(entries) = fs::read_dir(session_dir) else {
        return "pvp";
    };
    let mut has_pve = false;
    let mut has_pvps = false;
    for entry in entries.flatten() {
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".log") || !lower.contains("backend") {
            continue;
        }
        if let Ok(file) = File::open(&p) {
            let reader = BufReader::new(file);
            for line in reader.lines().map_while(Result::ok) {
                match detect_session_mode_from_backend(&line) {
                    "pve" => {
                        has_pve = true;
                        break;
                    }
                    "pvps" => has_pvps = true,
                    _ => {}
                }
            }
        }
        if has_pve {
            break;
        }
    }
    if has_pve {
        "pve"
    } else if has_pvps {
        "pvps"
    } else {
        "pvp"
    }
}

pub fn is_push_notification_log(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".log") && lower.contains("push-notifications")
}

fn collect_push_notification_logs(root: &Path) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let Ok(entries) = fs::read_dir(root) else {
        return results;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            results.extend(collect_push_notification_logs(&p));
        } else if is_push_notification_log(&p) {
            results.push(p);
        }
    }
    results
}

pub fn find_latest_push_notification_log(root: &Path) -> Option<PathBuf> {
    let logs = collect_push_notification_logs(root);
    logs.into_iter()
        .filter_map(|p| {
            let modified = fs::metadata(&p).ok()?.modified().ok()?;
            Some((modified, p))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

/// 将一批事件写入进度存储；pvps 模式会按 season_start_sec 过滤上赛季旧事件
pub fn apply_events_to_store(
    store: &mut QuestProgressStore,
    mode: &str,
    events: &[QuestLogEvent],
) -> bool {
    let norm = normalize_progress_mode(mode);
    let season_start = store.season_start_sec;
    let season_id = store.season_id.clone();
    let entry = store.modes.entry(norm.to_string()).or_default();

    if norm == "pvps" && entry.season_id.as_deref() != Some(season_id.as_str()) {
        // 新赛季开启，自动重置旧赛季 pvps 进度
        *entry = ModeQuestProgress {
            season_id: Some(season_id),
            ..Default::default()
        };
    }

    let mut changed = false;
    for ev in events {
        if norm == "pvps" {
            if let Some(dt) = ev.dt_sec {
                if dt < season_start {
                    continue;
                }
            }
        }
        match ev.kind {
            QuestEventKind::Completed => {
                if entry.auto_completed.insert(ev.task_id.clone()) {
                    changed = true;
                }
                if entry.auto_accepted.insert(ev.task_id.clone()) {
                    changed = true;
                }
            }
            QuestEventKind::Accepted => {
                if entry.auto_accepted.insert(ev.task_id.clone()) {
                    changed = true;
                }
            }
            QuestEventKind::Failed => {}
        }
    }

    changed
}

fn now_unix_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn scan_all_logs_into_store(
    app: &AppHandle,
    logs_dir: &str,
    target_mode: Option<&str>,
) -> Result<ScanQuestLogsResult, String> {
    let dir = PathBuf::from(logs_dir.trim());
    if logs_dir.trim().is_empty() || !dir.is_dir() {
        return Err(format!("日志目录无效或不存在: {logs_dir}"));
    }

    let filter_mode = target_mode.map(normalize_progress_mode);
    let mut store = load_quest_progress(app);
    ensure_modes(&mut store);

    let mut scanned_files = 0usize;
    let mut skipped_files = 0usize;
    let mut parsed_events = 0usize;

    let files = collect_push_notification_logs(&dir);
    for file_path in files {
        let mode = file_path
            .parent()
            .map(detect_session_mode_in_dir)
            .unwrap_or("pvp");
        if let Some(only) = filter_mode {
            if mode != only {
                continue;
            }
        }
        let Ok(file) = File::open(&file_path) else {
            skipped_files += 1;
            continue;
        };
        let Ok(events) = parse_push_notification_reader(BufReader::new(file)) else {
            skipped_files += 1;
            continue;
        };
        scanned_files += 1;
        parsed_events += events.len();
        if !events.is_empty() {
            apply_events_to_store(&mut store, mode, &events);
        }
    }

    let ts = now_unix_sec();
    store.last_scanned_at = ts;
    if let Some(only) = filter_mode {
        store.modes.entry(only.to_string()).or_default().last_scanned_at = ts;
    } else {
        for &m in PROGRESS_MODES {
            store.modes.entry(m.to_string()).or_default().last_scanned_at = ts;
        }
    }

    save_quest_progress(app, &store)?;
    Ok(ScanQuestLogsResult {
        store,
        mode: filter_mode.unwrap_or("all").to_string(),
        scanned_files,
        skipped_files,
        parsed_events,
    })
}

fn parse_prereqs_from_tasks_json(payload: &Value) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let Some(tasks_obj) = payload
        .get("data")
        .and_then(|v| v.get("tasks"))
        .and_then(|v| v.as_object())
    else {
        return out;
    };

    for (task_id, task_val) in tasks_obj {
        let Some(reqs) = task_val.get("taskRequirements").and_then(|v| v.as_array()) else {
            continue;
        };
        let mut required_ids = Vec::new();
        for req in reqs {
            let Some(statuses) = req.get("status").and_then(|v| v.as_array()) else {
                continue;
            };
            // 仅当严格要求 status == ["complete"] 时才纳入推断链，排除分支/失败/进行中依赖
            if statuses.len() == 1 && statuses[0].as_str() == Some("complete") {
                if let Some(pid) = req.get("task").and_then(|v| v.as_str()) {
                    let pid = pid.trim();
                    if !pid.is_empty() && !required_ids.iter().any(|x| x == pid) {
                        required_ids.push(pid.to_string());
                    }
                }
            }
        }
        if !required_ids.is_empty() {
            out.insert(task_id.clone(), required_ids);
        }
    }

    out
}

pub async fn sync_season_and_prereqs(
    app: &AppHandle,
    proxy_url: Option<String>,
) -> Result<SeasonAndPrereqsPayload, String> {
    let mut builder = reqwest::Client::builder()
        .user_agent("TarkovMap-Desktop/0.1.0")
        .connect_timeout(Duration::from_secs(12));

    if let Some(raw_proxy) = proxy_url {
        let trimmed = raw_proxy.trim();
        if !trimmed.is_empty() {
            let proxy = reqwest::Proxy::all(trimmed)
                .map_err(|e| format!("代理地址无效（{trimmed}）：{e}"))?;
            builder = builder.proxy(proxy);
        }
    }

    let client = builder
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败：{e}"))?;

    let season_resp = client
        .get("https://json.tarkov.dev/pvp-season/season")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("请求赛季信息失败：{e}"))?;
    if !season_resp.status().is_success() {
        return Err(format!("请求赛季信息返回状态码 {}", season_resp.status()));
    }
    let season_json: Value = season_resp
        .json()
        .await
        .map_err(|e| format!("解析赛季信息失败：{e}"))?;

    let season_id = season_json
        .get("data")
        .and_then(|v| v.get("id"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "赛季响应缺少 data.id".to_string())?;
    let season_start_ms = season_json
        .get("data")
        .and_then(|v| v.get("start"))
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "赛季响应缺少 data.start".to_string())?;
    let season_start_sec = season_start_ms / 1000;

    let tasks_resp = client
        .get("https://json.tarkov.dev/pvp-season/tasks")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("请求任务链数据失败：{e}"))?;
    if !tasks_resp.status().is_success() {
        return Err(format!("请求任务链数据返回状态码 {}", tasks_resp.status()));
    }
    let tasks_json: Value = tasks_resp
        .json()
        .await
        .map_err(|e| format!("解析任务链数据失败：{e}"))?;

    let prereqs = parse_prereqs_from_tasks_json(&tasks_json);

    let mut store = load_quest_progress(app);
    ensure_modes(&mut store);
    if store.season_id != season_id {
        store.season_id = season_id.clone();
        store.season_start_sec = season_start_sec;
        store.modes.insert(
            "pvps".to_string(),
            ModeQuestProgress {
                season_id: Some(season_id.clone()),
                ..Default::default()
            },
        );
    } else {
        store.season_start_sec = season_start_sec;
    }
    save_quest_progress(app, &store)?;

    Ok(SeasonAndPrereqsPayload {
        season_id,
        season_start_sec,
        prereqs,
        store,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_push_notifications_and_filters_last_season() {
        let sample = r#"
        {
          "type": 12,
          "dt": 1789000000,
          "text": "quest started",
          "templateId": "5936d90786f7742b1420ba5b successMessageText"
        }
        {
          "type": 12,
          "dt": 1798804506,
          "text": "quest started",
          "templateId": "5b47926a86f7747ccc057c15 successMessageText"
        }
        {
          "type": 12,
          "dt": 1798804511,
          "templateId": "5ae448bf86f7744d733e55ee description"
        }
        "#;

        let events = parse_push_notification_events(sample);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].kind, QuestEventKind::Completed);
        assert_eq!(events[0].dt_sec, Some(1789000000));
        assert_eq!(events[1].kind, QuestEventKind::Completed);
        assert_eq!(events[2].kind, QuestEventKind::Accepted);

        let mut store = QuestProgressStore::default();
        apply_events_to_store(&mut store, "pvps", &events);
        let pvps = store.modes.get("pvps").unwrap();
        // 上赛季时间戳 (< 1791204695) 必须被排除
        assert!(!pvps.auto_completed.contains("5936d90786f7742b1420ba5b"));
        // 本赛季完成与接取应保留
        assert!(pvps.auto_completed.contains("5b47926a86f7747ccc057c15"));
        assert!(pvps.auto_accepted.contains("5ae448bf86f7744d733e55ee"));
    }

    #[test]
    fn detects_mode_from_backend_domains() {
        assert_eq!(
            detect_session_mode_from_backend(
                "https://gw-pvp.escapefromtarkov.com/client/game/mode\nhttps://gw-pve.escapefromtarkov.ru/v2/client/game/start"
            ),
            "pve"
        );
        assert_eq!(
            detect_session_mode_from_backend(
                "https://gw-pvp.escapefromtarkov.com/client/game/mode\nhttps://gw-pvp-season.escapefromtarkov.ru/v2/client/game/start"
            ),
            "pvps"
        );
        assert_eq!(
            detect_session_mode_from_backend(
                "https://gw-pvp.escapefromtarkov.com/client/game/mode\nhttps://gw-pvp.escapefromtarkov.com/v2/client/game/start"
            ),
            "pvp"
        );
    }
}
