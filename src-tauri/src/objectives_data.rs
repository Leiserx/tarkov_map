use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const OBJECTIVES_CACHE_FILE: &str = "map-objectives-cache.json";
const EFTARKOV_BASE: &str = "https://www.eftarkov.com";

struct EftMapSpec {
    map_id: &'static str,
    eft_id: &'static str,
    /// wx = a*ex + b*ey + c, wz = d*ex + e*ey + f
    affine: [f64; 6],
    default_layer: &'static str,
}

const EFT_MAPS: &[EftMapSpec] = &[
    EftMapSpec {
        map_id: "customs",
        eft_id: "56f40101d2720b2a4d8b45d6",
        affine: [-0.5, 0.0, 800.0, 0.0, 0.5, -300.0],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "woods",
        eft_id: "5704e3c2d2720bac5b8b4567",
        affine: [-0.5, 0.0, 601.69, 0.0, 0.5, -921.86],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "interchange",
        eft_id: "5714dbc024597771384a510d",
        affine: [-0.5, 0.0, 582.725, 0.0, 0.5, -486.55],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "shoreline",
        eft_id: "5704e554d2720bac5b8b456e",
        affine: [-1.0, 0.0, 570.0, 0.0, 1.0, -450.0],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "streets-of-tarkov",
        eft_id: "5714dc692459777137212e12",
        affine: [-0.5, 0.0, 329.5, 0.0, 0.5, -309.7185],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "lighthouse",
        eft_id: "5704e4dad2720bb55b8b4567",
        affine: [-1.0, 0.0, 550.0, 0.0, 1.0, -1050.0],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "ground-zero",
        eft_id: "653e6760052c01c1c805532f",
        affine: [-0.50871, -0.007973, 311.092993, 0.003123, 0.510052, -156.230029],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "factory",
        eft_id: "55f2d3fd4bdc2d5f408b4567",
        affine: [0.0, -0.1, 85.0, -0.1, 0.0, 80.0],
        default_layer: "Ground_Floor",
    },
    EftMapSpec {
        map_id: "the-lab",
        eft_id: "5b0fc42d86f7744a585f9105",
        affine: [-0.000122, 0.09992443, -286.82769603, 0.10007084, 0.0000225, -461.04602007],
        default_layer: "First_Level",
    },
    EftMapSpec {
        map_id: "reserve",
        eft_id: "5704e5fad2720bc05b8b4567",
        affine: [-0.48153, 0.129431, 221.164847, 0.129431, 0.48153, -327.639194],
        default_layer: "Ground_Level",
    },
    EftMapSpec {
        map_id: "labyrinth",
        eft_id: "6733700029c367a3d40b02af",
        affine: [0.00007561, 0.10004112, -60.22710599, 0.0999715, 0.00011236, -48.48298413],
        default_layer: "main",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapObjectiveLocation {
    pub id: String,
    pub title: String,
    pub floor: String,
    pub layer_id: String,
    pub position: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapObjectiveEntry {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trader: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objectives: Option<Vec<String>>,
    #[serde(default)]
    pub locations: Vec<MapObjectiveLocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapObjectivesCache {
    pub updated_at: u64,
    pub source: String,
    pub objectives: BTreeMap<String, Vec<MapObjectiveEntry>>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

fn cache_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录: {e}"))?;
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    }
    Ok(dir.join(OBJECTIVES_CACHE_FILE))
}

pub fn load_objectives_cache(app: &AppHandle) -> Option<MapObjectivesCache> {
    let path = cache_file_path(app).ok()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn save_objectives_cache(app: &AppHandle, cache: &MapObjectivesCache) -> Result<(), String> {
    let path = cache_file_path(app)?;
    let json =
        serde_json::to_string_pretty(cache).map_err(|e| format!("序列化任务数据缓存失败: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("写入任务数据缓存失败: {e}"))?;
    Ok(())
}

pub fn reset_objectives_cache(app: &AppHandle) -> Result<(), String> {
    let path = cache_file_path(app)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除任务数据缓存失败: {e}"))?;
    }
    Ok(())
}

fn map_floor_to_layer_id(spec: &EftMapSpec, floor_key: &str) -> String {
    let mapped = match spec.map_id {
        "customs" | "shoreline" | "ground-zero" => match floor_key {
            "-1" => "Underground_Level",
            "2" => "Second_Floor",
            "3" => "Third_Floor",
            _ => spec.default_layer,
        },
        "streets-of-tarkov" => match floor_key {
            "-1" => "Underground_Level",
            "2" => "Second_Floor",
            "3" => "Third_Floor",
            "4" => "Fourth_Floor",
            "5" => "Fifth_Floor",
            _ => spec.default_layer,
        },
        "interchange" => match floor_key {
            "2" => "First_Floor",
            "3" => "Second_Floor",
            _ => spec.default_layer,
        },
        "factory" => match floor_key {
            "-1" => "Basement",
            "2" => "Second_Floor",
            "3" => "Third_Floor",
            _ => spec.default_layer,
        },
        "the-lab" => match floor_key {
            "-1" => "Technical_Level",
            "2" => "Second_Level",
            _ => spec.default_layer,
        },
        "reserve" => match floor_key {
            "-1" => "Bunkers",
            _ => spec.default_layer,
        },
        _ => spec.default_layer,
    };
    mapped.to_string()
}

fn round6(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}

fn apply_affine(affine: &[f64; 6], ex: f64, ey: f64) -> [f64; 2] {
    let wx = affine[0] * ex + affine[1] * ey + affine[2];
    let wz = affine[3] * ex + affine[4] * ey + affine[5];
    [round6(wx), round6(wz)]
}

fn parse_f64(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn normalize_image_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        Some(s.to_string())
    } else if s.starts_with('/') {
        Some(format!("{EFTARKOV_BASE}{s}"))
    } else {
        Some(format!("{EFTARKOV_BASE}/{s}"))
    }
}

fn extract_images(marker: &Value) -> Option<Vec<String>> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();

    if let Some(arr) = marker.get("image_urls").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(s) = item.as_str().and_then(normalize_image_url) {
                if seen.insert(s.clone()) {
                    urls.push(s);
                }
            }
        }
    }
    if urls.is_empty() {
        if let Some(s) = marker
            .get("image_url")
            .and_then(|v| v.as_str())
            .and_then(normalize_image_url)
        {
            urls.push(s);
        }
    }

    if urls.is_empty() {
        None
    } else {
        Some(urls)
    }
}

fn extract_area(marker: &Value, affine: &[f64; 6]) -> Option<Vec<[f64; 2]>> {
    let pts = marker.get("area_points").and_then(|v| v.as_array())?;
    if pts.len() < 3 {
        return None;
    }
    let mut out = Vec::with_capacity(pts.len());
    for pt in pts {
        let ex = parse_f64(pt.get("x"))?;
        let ey = parse_f64(pt.get("y"))?;
        out.push(apply_affine(affine, ex, ey));
    }
    Some(out)
}

pub fn extract_map_json_from_html(html: &str) -> Result<Value, String> {
    let needle = "{\"mapId\"";
    let start = html
        .find(needle)
        .ok_or_else(|| "页面中未找到 eftarkov 地图内嵌 JSON 数据".to_string())?;
    let rest = &html[start..];
    let end = rest
        .find("</script>")
        .ok_or_else(|| "eftarkov 地图内嵌 JSON 未正常闭合".to_string())?;
    let json_str = rest[..end].trim();
    serde_json::from_str::<Value>(json_str)
        .map_err(|e| format!("解析 eftarkov 地图 JSON 失败：{e}"))
}

fn build_single_map_objectives(
    spec: &EftMapSpec,
    data: &Value,
    existing: &[MapObjectiveEntry],
) -> Vec<MapObjectiveEntry> {
    let mut existing_by_id: HashMap<&str, &MapObjectiveEntry> = HashMap::new();
    for entry in existing {
        existing_by_id.insert(entry.id.as_str(), entry);
    }

    let task_titles = data.get("taskTitles").and_then(|v| v.as_object());
    let markers = data
        .get("markers")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);

    let mut entries_by_key: HashMap<String, MapObjectiveEntry> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut loc_seen: HashMap<String, HashSet<String>> = HashMap::new();

    for marker in markers {
        let Some(marker_id) = marker.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let (Some(ex), Some(ey)) = (parse_f64(marker.get("x")), parse_f64(marker.get("y"))) else {
            continue;
        };
        let floor_key = marker
            .get("floor_key")
            .and_then(|v| v.as_str())
            .unwrap_or("1")
            .to_string();
        let layer_id = map_floor_to_layer_id(spec, &floor_key);
        let position = apply_affine(&spec.affine, ex, ey);
        let area = extract_area(marker, &spec.affine);
        let images = extract_images(marker);
        let raw_title = marker
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let raw_desc = marker
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let loc_title = if !raw_desc.is_empty() {
            raw_desc.to_string()
        } else {
            raw_title.to_string()
        };

        let cat_path = marker
            .get("category_path")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let task_id = marker
            .get("task_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let story_rels = marker
            .get("story_relations")
            .and_then(|v| v.as_array())
            .filter(|arr| !arr.is_empty());

        if let Some(tid) = task_id {
            let key = format!("task:{tid}");
            if !entries_by_key.contains_key(&key) {
                let prev = existing_by_id.get(tid).copied();
                let name = task_titles
                    .and_then(|m| m.get(tid))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or_else(|| prev.map(|p| p.name.as_str()))
                    .unwrap_or(raw_title)
                    .to_string();
                let search = prev
                    .and_then(|p| p.search.clone())
                    .unwrap_or_else(|| name.clone());
                let trader = prev.and_then(|p| p.trader.clone());
                let objectives = prev.and_then(|p| p.objectives.clone());
                entries_by_key.insert(
                    key.clone(),
                    MapObjectiveEntry {
                        id: tid.to_string(),
                        kind: "task".to_string(),
                        name,
                        trader,
                        search: Some(search),
                        objectives,
                        locations: Vec::new(),
                    },
                );
                order.push(key.clone());
            }
            let seen = loc_seen.entry(key.clone()).or_default();
            if seen.insert(marker_id.to_string()) {
                if let Some(entry) = entries_by_key.get_mut(&key) {
                    entry.locations.push(MapObjectiveLocation {
                        id: marker_id.to_string(),
                        title: loc_title.clone(),
                        floor: floor_key.clone(),
                        layer_id: layer_id.clone(),
                        position,
                        area: area.clone(),
                        images: images.clone(),
                    });
                }
            }
        } else if let Some(rels) = story_rels {
            for rel in rels {
                let Some(sid) = rel
                    .get("storyline_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let key = format!("story:{sid}");
                if !entries_by_key.contains_key(&key) {
                    let prev = existing_by_id.get(sid).copied();
                    let s_title = rel
                        .get("storyline_title")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .or_else(|| prev.map(|p| p.name.as_str()))
                        .unwrap_or(raw_title)
                        .to_string();
                    let s_title_en = rel
                        .get("storyline_title_en")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("");
                    let search = prev.and_then(|p| p.search.clone()).or_else(|| {
                        if !s_title_en.is_empty() {
                            Some(format!("{s_title} {s_title_en}"))
                        } else {
                            Some(s_title.clone())
                        }
                    });
                    entries_by_key.insert(
                        key.clone(),
                        MapObjectiveEntry {
                            id: sid.to_string(),
                            kind: "story".to_string(),
                            name: s_title,
                            trader: None,
                            search,
                            objectives: prev.and_then(|p| p.objectives.clone()),
                            locations: Vec::new(),
                        },
                    );
                    order.push(key.clone());
                }
                let obj_title = rel
                    .get("objective_title")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| loc_title.clone());
                let seen = loc_seen.entry(key.clone()).or_default();
                if seen.insert(marker_id.to_string()) {
                    if let Some(entry) = entries_by_key.get_mut(&key) {
                        entry.locations.push(MapObjectiveLocation {
                            id: marker_id.to_string(),
                            title: obj_title,
                            floor: floor_key.clone(),
                            layer_id: layer_id.clone(),
                            position,
                            area: area.clone(),
                            images: images.clone(),
                        });
                    }
                }
            }
        } else if cat_path.contains("任务地点") && !raw_title.is_empty() {
            let key = format!("task:title:{raw_title}");
            if !entries_by_key.contains_key(&key) {
                entries_by_key.insert(
                    key.clone(),
                    MapObjectiveEntry {
                        id: marker_id.to_string(),
                        kind: "task".to_string(),
                        name: raw_title.to_string(),
                        trader: None,
                        search: Some(raw_title.to_string()),
                        objectives: None,
                        locations: Vec::new(),
                    },
                );
                order.push(key.clone());
            }
            let seen = loc_seen.entry(key.clone()).or_default();
            if seen.insert(marker_id.to_string()) {
                if let Some(entry) = entries_by_key.get_mut(&key) {
                    entry.locations.push(MapObjectiveLocation {
                        id: marker_id.to_string(),
                        title: loc_title,
                        floor: floor_key,
                        layer_id,
                        position,
                        area,
                        images,
                    });
                }
            }
        }
    }

    let mut result = Vec::with_capacity(order.len() + existing.len());
    let mut included_ids: HashSet<String> = HashSet::new();
    for key in order {
        if let Some(entry) = entries_by_key.remove(&key) {
            included_ids.insert(entry.id.clone());
            result.push(entry);
        }
    }

    // 保留无坐标的击杀/收集类内置任务（eftarkov 地图标记不包含此类任务）
    for prev in existing {
        if prev.locations.is_empty() && !included_ids.contains(&prev.id) {
            result.push(prev.clone());
        }
    }

    result
}

pub async fn sync_objectives_from_eftarkov(
    app: &AppHandle,
    proxy_url: Option<String>,
    existing: BTreeMap<String, Vec<MapObjectiveEntry>>,
) -> Result<MapObjectivesCache, String> {
    let mut builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) TarkovMap-Desktop/0.1.0")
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

    let mut objectives = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut succeeded = 0usize;

    for spec in EFT_MAPS {
        let url = format!("{EFTARKOV_BASE}/map/{}", spec.eft_id);
        let prev_entries = existing.get(spec.map_id).map(|v| v.as_slice()).unwrap_or(&[]);
        match client
            .get(&url)
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(html) => match extract_map_json_from_html(&html) {
                    Ok(data) => {
                        let built = build_single_map_objectives(spec, &data, prev_entries);
                        objectives.insert(spec.map_id.to_string(), built);
                        succeeded += 1;
                    }
                    Err(e) => {
                        warnings.push(format!("{} 解析失败，已保留原数据：{e}", spec.map_id));
                        objectives.insert(spec.map_id.to_string(), prev_entries.to_vec());
                    }
                },
                Err(e) => {
                    warnings.push(format!("{} 读取响应失败，已保留原数据：{e}", spec.map_id));
                    objectives.insert(spec.map_id.to_string(), prev_entries.to_vec());
                }
            },
            Ok(resp) => {
                warnings.push(format!(
                    "{} 返回状态码 {}，已保留原数据",
                    spec.map_id,
                    resp.status()
                ));
                objectives.insert(spec.map_id.to_string(), prev_entries.to_vec());
            }
            Err(e) => {
                warnings.push(format!("{} 请求失败，已保留原数据：{e}", spec.map_id));
                objectives.insert(spec.map_id.to_string(), prev_entries.to_vec());
            }
        }
    }

    if succeeded == 0 {
        return Err("未能从 eftarkov.com 获取任何地图的任务数据，请检查网络或代理设置".to_string());
    }

    let updated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let cache = MapObjectivesCache {
        updated_at,
        source: "www.eftarkov.com".to_string(),
        objectives,
        warnings,
    };

    save_objectives_cache(app, &cache)?;
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_eftarkov_html_and_preserves_nopin_tasks() {
        let html = r#"<html><script>{"mapId":"56f40101d2720b2a4d8b45d6","taskTitles":{"t1":"测试任务"},"markers":[{"id":"m1","task_id":"t1","floor_key":"2","category_path":"任务相关 - 任务地点","title":"测试任务","description":"前往二楼拿取","x":"1235.595","y":"929.494","image_urls":["/uploads/infoImg/a.webp"],"area_points":[{"x":948.147,"y":592.786},{"x":982.038,"y":343.289},{"x":1194.759,"y":381.507}]},{"id":"s1","floor_key":"3","category_path":"剧情相关 - 剧情地点","title":"剧情标题","description":"","x":"1232.002","y":"966.464","story_relations":[{"storyline_id":"st1","storyline_title":"他们已经来了","storyline_title_en":"They Are Already Here","objective_title":"收集情报"}]}]}</script></html>"#;
        let data = extract_map_json_from_html(html).unwrap();

        let existing = vec![
            MapObjectiveEntry {
                id: "t1".to_string(),
                kind: "task".to_string(),
                name: "测试任务".to_string(),
                trader: Some("Prapor".to_string()),
                search: Some("测试任务 Test Task".to_string()),
                objectives: Some(vec!["步骤1".to_string()]),
                locations: Vec::new(),
            },
            MapObjectiveEntry {
                id: "nopin".to_string(),
                kind: "task".to_string(),
                name: "击杀Scav".to_string(),
                trader: Some("Prapor".to_string()),
                search: None,
                objectives: None,
                locations: Vec::new(),
            },
        ];

        let built = build_single_map_objectives(&EFT_MAPS[0], &data, &existing);
        assert_eq!(built.len(), 3);

        let task = built.iter().find(|e| e.id == "t1").unwrap();
        assert_eq!(task.trader.as_deref(), Some("Prapor"));
        assert_eq!(task.locations[0].layer_id, "Second_Floor");
        assert_eq!(task.locations[0].position, [182.2025, 164.747]);
        assert_eq!(
            task.locations[0].images.as_ref().unwrap()[0],
            "https://www.eftarkov.com/uploads/infoImg/a.webp"
        );
        assert_eq!(task.locations[0].area.as_ref().unwrap()[0], [325.9265, -3.607]);

        let story = built.iter().find(|e| e.id == "st1").unwrap();
        assert_eq!(story.kind, "story");
        assert_eq!(story.name, "他们已经来了");
        assert_eq!(story.locations[0].layer_id, "Third_Floor");

        assert!(built.iter().any(|e| e.id == "nopin"));
        let _ = json!({});
    }
}
