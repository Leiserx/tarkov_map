use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const LEGACY_CACHE_FILE: &str = "map-points-cache.json";
const TARKOV_DEV_META_URL: &str =
    "https://raw.githubusercontent.com/the-hideout/tarkov-dev/main/src/data/maps.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MapPointsCaches {
    pub regular: Option<MapPointsCache>,
    pub pvp_season: Option<MapPointsCache>,
}

pub fn normalize_game_mode(game_mode: &str) -> &'static str {
    match game_mode.trim() {
        "pvp-season" => "pvp-season",
        _ => "regular",
    }
}

const TARGET_MAPS: &[&str] = &[
    "streets-of-tarkov",
    "ground-zero",
    "ground-zero-21",
    "customs",
    "factory",
    "night-factory",
    "interchange",
    "the-lab",
    "lighthouse",
    "reserve",
    "shoreline",
    "woods",
    "labyrinth",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapExtractItem {
    pub name: String,
    pub faction: String,
    pub position: [f64; 2],
    pub layer_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapTransitItem {
    pub description: String,
    pub position: [f64; 2],
    pub layer_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MapPointsData {
    #[serde(default)]
    pub extracts: Vec<MapExtractItem>,
    #[serde(default)]
    pub transits: Vec<MapTransitItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapPointsCache {
    pub updated_at: u64,
    pub source: String,
    pub game_mode: String,
    pub points: BTreeMap<String, MapPointsData>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

fn cache_file_path(app: &AppHandle, game_mode: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法获取配置目录: {e}"))?;
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    }
    let mode = normalize_game_mode(game_mode);
    Ok(dir.join(format!("map-points-{mode}.json")))
}

fn load_single_cache(path: &PathBuf) -> Option<MapPointsCache> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn load_map_points_caches(app: &AppHandle) -> MapPointsCaches {
    let mut regular = cache_file_path(app, "regular")
        .ok()
        .and_then(|p| load_single_cache(&p));
    let pvp_season = cache_file_path(app, "pvp-season")
        .ok()
        .and_then(|p| load_single_cache(&p));

    // 兼容旧版单文件缓存 map-points-cache.json
    if regular.is_none() {
        if let Ok(dir) = app.path().app_config_dir() {
            let legacy = dir.join(LEGACY_CACHE_FILE);
            if let Some(cache) = load_single_cache(&legacy) {
                if cache.game_mode == "regular" || cache.game_mode == "pve" {
                    regular = Some(cache);
                }
            }
        }
    }

    MapPointsCaches {
        regular,
        pvp_season,
    }
}

pub fn save_map_points_cache(app: &AppHandle, cache: &MapPointsCache) -> Result<(), String> {
    let path = cache_file_path(app, &cache.game_mode)?;
    let json =
        serde_json::to_string_pretty(cache).map_err(|e| format!("序列化地图数据缓存失败: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("写入地图数据缓存失败: {e}"))?;
    Ok(())
}

pub fn reset_map_points_cache(app: &AppHandle, game_mode: &str) -> Result<(), String> {
    let mode = normalize_game_mode(game_mode);
    let path = cache_file_path(app, mode)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除地图数据缓存失败: {e}"))?;
    }
    if mode == "regular" {
        if let Ok(dir) = app.path().app_config_dir() {
            let legacy = dir.join(LEGACY_CACHE_FILE);
            if legacy.exists() {
                let _ = fs::remove_file(legacy);
            }
        }
    }
    Ok(())
}

fn default_layer_for_map(map_id: &str) -> &'static str {
    match map_id {
        "factory" | "night-factory" => "Ground_Floor",
        "the-lab" => "First_Level",
        "labyrinth" => "main",
        _ => "Ground_Level",
    }
}

fn map_layer_name(map_id: &str, layer_name: &str) -> Option<&'static str> {
    match map_id {
        "streets-of-tarkov" => match layer_name {
            "Underground" => Some("Underground_Level"),
            "2nd Floor" => Some("Second_Floor"),
            "3rd Floor" => Some("Third_Floor"),
            "4th Floor" => Some("Fourth_Floor"),
            "5th Floor" => Some("Fifth_Floor"),
            _ => None,
        },
        "ground-zero" | "ground-zero-21" => match layer_name {
            "Garage" => Some("Underground_Level"),
            "2nd Floor" => Some("Second_Floor"),
            "3rd Floor" => Some("Third_Floor"),
            _ => None,
        },
        "customs" => match layer_name {
            "Underground" => Some("Underground_Level"),
            "2nd Floor" => Some("Second_Floor"),
            "3rd Floor" | "4th Floor" => Some("Third_Floor"),
            _ => None,
        },
        "factory" | "night-factory" => match layer_name {
            "Tunnels" => Some("Basement"),
            "2nd Floor" => Some("Second_Floor"),
            "3rd Floor" => Some("Third_Floor"),
            _ => None,
        },
        "interchange" => match layer_name {
            "2nd Floor" => Some("First_Floor"),
            "3rd Floor" => Some("Second_Floor"),
            _ => None,
        },
        "the-lab" => match layer_name {
            "Technical" => Some("Technical_Level"),
            "Second Level" => Some("Second_Level"),
            _ => None,
        },
        "reserve" => match layer_name {
            "Bunkers" => Some("Bunkers"),
            _ => None,
        },
        "shoreline" => match layer_name {
            "Underground" => Some("Underground_Level"),
            _ => None,
        },
        _ => None,
    }
}

fn is_excluded_extract(map_id: &str, extract_key: &str) -> bool {
    // 已知 tarkov.dev 上游串图异常数据（Pinewood 位于街区，Scav 地堡位于森林）
    map_id == "ground-zero" && matches!(extract_key, "Exit_E10_coop" | "East Gate")
}

fn point_in_bounds(x: f64, z: f64, bounds_arr: &[Value]) -> bool {
    for b in bounds_arr {
        let Some(pair) = b.as_array() else { continue };
        if pair.len() < 2 {
            continue;
        }
        let (Some(p0), Some(p1)) = (pair[0].as_array(), pair[1].as_array()) else {
            continue;
        };
        if p0.len() < 2 || p1.len() < 2 {
            continue;
        }
        let (Some(x0), Some(z0), Some(x1), Some(z1)) =
            (p0[0].as_f64(), p0[1].as_f64(), p1[0].as_f64(), p1[1].as_f64())
        else {
            continue;
        };
        let (x_min, x_max) = (x0.min(x1), x0.max(x1));
        let (z_min, z_max) = (z0.min(z1), z0.max(z1));
        if x >= x_min && x <= x_max && z >= z_min && z <= z_max {
            return true;
        }
    }
    false
}

fn resolve_layer_id(map_id: &str, x: f64, y: f64, z: f64, meta: Option<&Value>) -> String {
    let default_layer = default_layer_for_map(map_id).to_string();
    let Some(meta_arr) = meta.and_then(|v| v.as_array()) else {
        return default_layer;
    };
    let meta_key = match map_id {
        "night-factory" => "factory",
        "ground-zero-21" => "ground-zero",
        other => other,
    };
    let Some(entry) = meta_arr
        .iter()
        .find(|e| e.get("normalizedName").and_then(|v| v.as_str()) == Some(meta_key))
    else {
        return default_layer;
    };
    let Some(layers) = entry
        .get("maps")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|m| m.get("layers"))
        .and_then(|v| v.as_array())
    else {
        return default_layer;
    };

    // 优先匹配带 2D 边界的区域，再匹配无边界的全局楼层高度
    for bounded_pass in [true, false] {
        for layer in layers {
            let Some(layer_name) = layer.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(mapped_id) = map_layer_name(map_id, layer_name) else {
                continue;
            };
            let Some(extents) = layer.get("extents").and_then(|v| v.as_array()) else {
                continue;
            };
            for ext in extents {
                let bounds_opt = ext
                    .get("bounds")
                    .and_then(|v| v.as_array())
                    .filter(|arr| !arr.is_empty());
                if bounds_opt.is_some() != bounded_pass {
                    continue;
                }
                let Some(height) = ext.get("height").and_then(|v| v.as_array()) else {
                    continue;
                };
                if height.len() < 2 {
                    continue;
                }
                let (Some(h_min), Some(h_max)) = (height[0].as_f64(), height[1].as_f64()) else {
                    continue;
                };
                if y < h_min || y > h_max {
                    continue;
                }
                if let Some(bounds) = bounds_opt {
                    if point_in_bounds(x, z, bounds) {
                        return mapped_id.to_string();
                    }
                } else {
                    return mapped_id.to_string();
                }
            }
        }
    }

    default_layer
}

fn collect_faction_map(map_val: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some(extracts) = map_val.get("extracts").and_then(|v| v.as_array()) {
        for e in extracts {
            if let (Some(key), Some(faction)) = (
                e.get("name").and_then(|v| v.as_str()),
                e.get("faction").and_then(|v| v.as_str()),
            ) {
                out.insert(key.to_string(), faction.to_string());
            }
        }
    }
    out
}

fn extract_position(val: &Value) -> Option<(f64, f64, f64)> {
    let pos = val.get("position")?;
    Some((
        pos.get("x")?.as_f64()?,
        pos.get("y")?.as_f64()?,
        pos.get("z")?.as_f64()?,
    ))
}

fn translate(dict: Option<&serde_json::Map<String, Value>>, key: &str) -> Option<String> {
    dict?.get(key)?
        .as_str()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
}

pub fn build_map_points_from_json(
    maps_payload: &Value,
    zh_payload: &Value,
    en_payload: &Value,
    meta_payload: Option<&Value>,
    fallback_labyrinth: Option<MapPointsData>,
    game_mode: &str,
    mut warnings: Vec<String>,
) -> Result<MapPointsCache, String> {
    let maps_obj = maps_payload
        .get("data")
        .and_then(|v| v.get("maps"))
        .and_then(|v| v.as_object())
        .ok_or_else(|| "tarkov.dev 地图数据格式无效（缺少 data.maps）".to_string())?;

    let zh_dict = zh_payload.get("data").and_then(|v| v.as_object());
    let en_dict = en_payload.get("data").and_then(|v| v.as_object());

    let mut by_norm: HashMap<String, &Value> = HashMap::new();
    let mut map_id_to_zh: HashMap<String, String> = HashMap::new();
    for map_val in maps_obj.values() {
        if let Some(norm) = map_val.get("normalizedName").and_then(|v| v.as_str()) {
            by_norm.insert(norm.to_string(), map_val);
        }
        if let Some(id) = map_val.get("id").and_then(|v| v.as_str()) {
            let raw_name = map_val.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let label = translate(zh_dict, raw_name)
                .or_else(|| translate(en_dict, raw_name))
                .unwrap_or_else(|| raw_name.to_string());
            map_id_to_zh.insert(id.to_string(), label);
        }
    }

    let factory_factions = by_norm
        .get("factory")
        .map(|v| collect_faction_map(v))
        .unwrap_or_default();
    let gz_factions = by_norm
        .get("ground-zero")
        .map(|v| collect_faction_map(v))
        .unwrap_or_default();

    let mut points = BTreeMap::new();
    let mut filtered_count = 0usize;

    for &map_id in TARGET_MAPS {
        if map_id == "labyrinth" {
            if let Some(lab) = fallback_labyrinth.clone() {
                points.insert(map_id.to_string(), lab);
            } else if let Some(lab_val) = by_norm.get("the-labyrinth") {
                let extracts = lab_val
                    .get("extracts")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|e| {
                                let key = e.get("name")?.as_str()?;
                                let (x, _y, z) = extract_position(e)?;
                                let name = translate(zh_dict, key)
                                    .or_else(|| translate(en_dict, key))
                                    .unwrap_or_else(|| key.to_string());
                                let faction = e
                                    .get("faction")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("pmc")
                                    .to_string();
                                Some(MapExtractItem {
                                    name,
                                    faction,
                                    position: [x, z],
                                    layer_id: "main".to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                points.insert(
                    map_id.to_string(),
                    MapPointsData {
                        extracts,
                        transits: Vec::new(),
                    },
                );
            }
            continue;
        }

        let Some(map_val) = by_norm.get(map_id) else {
            warnings.push(format!("未在 tarkov.dev 返回中找到地图：{map_id}"));
            continue;
        };

        let faction_fallback = match map_id {
            "night-factory" => Some(&factory_factions),
            "ground-zero-21" => Some(&gz_factions),
            _ => None,
        };

        let mut extracts = Vec::new();
        if let Some(arr) = map_val.get("extracts").and_then(|v| v.as_array()) {
            for e in arr {
                let Some(key) = e.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                if is_excluded_extract(map_id, key) {
                    filtered_count += 1;
                    continue;
                }
                let Some((x, y, z)) = extract_position(e) else {
                    continue;
                };
                let name = translate(zh_dict, key)
                    .or_else(|| translate(en_dict, key))
                    .unwrap_or_else(|| key.to_string());
                let faction = e
                    .get("faction")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| faction_fallback.and_then(|m| m.get(key).cloned()))
                    .unwrap_or_else(|| "shared".to_string());
                let layer_id = resolve_layer_id(map_id, x, y, z, meta_payload);
                extracts.push(MapExtractItem {
                    name,
                    faction,
                    position: [x, z],
                    layer_id,
                });
            }
        }

        let mut transits = Vec::new();
        if let Some(arr) = map_val.get("transits").and_then(|v| v.as_array()) {
            for t in arr {
                let Some(key) = t.get("description").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Some((x, y, z)) = extract_position(t) else {
                    continue;
                };
                let mut description = translate(zh_dict, key);
                if description.as_deref() == Some(key) || description.is_none() {
                    let target_zh = t
                        .get("map")
                        .and_then(|v| v.as_str())
                        .and_then(|id| map_id_to_zh.get(id));
                    description = target_zh
                        .map(|n| format!("前往{n}"))
                        .or_else(|| translate(en_dict, key))
                        .or_else(|| Some(key.to_string()));
                }
                let layer_id = resolve_layer_id(map_id, x, y, z, meta_payload);
                transits.push(MapTransitItem {
                    description: description.unwrap_or_else(|| key.to_string()),
                    position: [x, z],
                    layer_id,
                });
            }
        }

        points.insert(map_id.to_string(), MapPointsData { extracts, transits });
    }

    if filtered_count > 0 {
        warnings.push(format!(
            "已自动过滤 {filtered_count} 条 tarkov.dev 上游中心区串图异常撤离点"
        ));
    }

    let updated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Ok(MapPointsCache {
        updated_at,
        source: "json.tarkov.dev".to_string(),
        game_mode: game_mode.to_string(),
        points,
        warnings,
    })
}

async fn fetch_json(client: &reqwest::Client, url: &str, timeout_secs: u64) -> Result<Value, String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(timeout_secs))
        .send()
        .await
        .map_err(|e| format!("请求 {url} 失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("请求 {url} 返回状态码 {}", resp.status()));
    }
    resp.json::<Value>()
        .await
        .map_err(|e| format!("解析 {url} JSON 失败：{e}"))
}

pub async fn sync_map_points_from_tarkov_dev(
    app: &AppHandle,
    game_mode: String,
    proxy_url: Option<String>,
    fallback_labyrinth: Option<MapPointsData>,
) -> Result<MapPointsCache, String> {
    let mode = normalize_game_mode(&game_mode);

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

    let maps_url = format!("https://json.tarkov.dev/{mode}/maps");
    let zh_url = format!("https://json.tarkov.dev/{mode}/maps_zh");
    let en_url = format!("https://json.tarkov.dev/{mode}/maps_en");

    let (maps_json, zh_json, en_json) = tokio::try_join!(
        fetch_json(&client, &maps_url, 25),
        fetch_json(&client, &zh_url, 20),
        fetch_json(&client, &en_url, 20),
    )?;

    let mut warnings = Vec::new();
    let meta_json = match fetch_json(&client, TARKOV_DEV_META_URL, 15).await {
        Ok(v) => Some(v),
        Err(err) => {
            warnings.push(format!("未能获取楼层边界元数据，已使用默认楼层（{err}）"));
            None
        }
    };

    let cache = build_map_points_from_json(
        &maps_json,
        &zh_json,
        &en_json,
        meta_json.as_ref(),
        fallback_labyrinth,
        mode,
        warnings,
    )?;

    save_map_points_cache(app, &cache)?;
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_points_filters_leaks_and_inherits_factions() {
        let maps = json!({
            "data": {
                "maps": {
                    "1": {
                        "id": "customs_id",
                        "normalizedName": "customs",
                        "name": "map_customs",
                        "extracts": [
                            {
                                "name": "ex_zb1011",
                                "faction": "pmc",
                                "position": { "x": 621.5, "y": -2.07, "z": -126.48 }
                            }
                        ],
                        "transits": [
                            {
                                "description": "tr_missing_key",
                                "map": "eol_id",
                                "position": { "x": 10.0, "y": 1.0, "z": 20.0 }
                            }
                        ]
                    },
                    "2": {
                        "id": "eol_id",
                        "normalizedName": "end-of-the-line",
                        "name": "map_eol",
                        "extracts": [],
                        "transits": []
                    },
                    "3": {
                        "id": "gz_id",
                        "normalizedName": "ground-zero",
                        "name": "map_gz",
                        "extracts": [
                            {
                                "name": "Exit_E10_coop",
                                "faction": "shared",
                                "position": { "x": -113.71, "y": -2.93, "z": 65.63 }
                            },
                            {
                                "name": "East Gate",
                                "faction": "scav",
                                "position": { "x": 220.43, "y": 20.54, "z": -705.8 }
                            },
                            {
                                "name": "ex_gz_valid",
                                "faction": "pmc",
                                "position": { "x": -19.5, "y": 23.7, "z": 114.9 }
                            }
                        ],
                        "transits": []
                    },
                    "4": {
                        "id": "gz21_id",
                        "normalizedName": "ground-zero-21",
                        "name": "map_gz21",
                        "extracts": [
                            {
                                "name": "ex_gz_valid",
                                "position": { "x": -19.5, "y": 23.7, "z": 114.9 }
                            }
                        ],
                        "transits": []
                    }
                }
            }
        });

        let zh = json!({
            "data": {
                "map_customs": "海关",
                "map_eol": "末路",
                "ex_zb1011": "ZB-1011",
                "ex_gz_valid": "警方封锁线"
            }
        });
        let en = json!({ "data": {} });
        let meta = json!([
            {
                "normalizedName": "customs",
                "maps": [{
                    "layers": [{
                        "name": "Underground",
                        "extents": [{
                            "height": [-1000.0, 0.5],
                            "bounds": [[[635.0, -137.0], [620.0, -125.0], "zb-1011"]]
                        }]
                    }]
                }]
            }
        ]);

        let lab_fallback = MapPointsData {
            extracts: vec![MapExtractItem {
                name: "向上通路".to_string(),
                faction: "pmc".to_string(),
                position: [-7.09, 38.92],
                layer_id: "main".to_string(),
            }],
            transits: Vec::new(),
        };

        let cache = build_map_points_from_json(
            &maps,
            &zh,
            &en,
            Some(&meta),
            Some(lab_fallback),
            "regular",
            Vec::new(),
        )
        .unwrap();

        let customs = cache.points.get("customs").unwrap();
        assert_eq!(customs.extracts.len(), 1);
        assert_eq!(customs.extracts[0].layer_id, "Underground_Level");
        assert_eq!(customs.transits[0].description, "前往末路");

        let gz = cache.points.get("ground-zero").unwrap();
        assert_eq!(gz.extracts.len(), 1);
        assert_eq!(gz.extracts[0].name, "警方封锁线");

        let gz21 = cache.points.get("ground-zero-21").unwrap();
        assert_eq!(gz21.extracts[0].faction, "pmc");

        let lab = cache.points.get("labyrinth").unwrap();
        assert_eq!(lab.extracts[0].position, [-7.09, 38.92]);
    }
}
