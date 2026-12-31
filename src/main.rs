// 台灣停車與電動車充電平台 / Taiwan Parking & EV Charging Platform
// Creator: HHHuang. License: MIT.
//
// 資料來源（2026-12-26 實測，免金鑰優先）：
//   1. 臺北市停車場資訊（臺北市停管處，免金鑰）XML 版即時更新：
//      TCMSV_alldesc.xml（靜態：場名/地址/費率/總格/充電格位/入口座標，實測 1,791 場）
//      TCMSV_allavailable.xml（即時剩位，實測 1,174 場，UPDATETIME 當日；-9=無資料）
//      注意：同名 JSON 版實測停滯於 2026-10-19，故本平台使用 XML 版並標示更新時間。
//      XML 版無充電槍即時狀態（JSON 版有但已停滯），充電可用數如實標示 null，不假造。
//   2. 新北市路外公共停車場資訊 + 公有路外停車場即時賸餘車位數（新北資料開放平臺，免金鑰）
//      實測各 1,333 筆（分頁 size=1000）；座標為 TWD97，本平台轉 WGS84；-9=無即時資料。
//      該資料集無充電欄位，充電格位標示 null。
//   3. 桃園市路外停車資訊（桃園資料開放平台，免金鑰，XML）
//      實測 252 場，含 totalSpace/surplusSpace/chargingSpaces/payGuide 與座標
//      （wgsX=緯度、wgsY=經度，欄位命名與直覺相反，依實測值判讀）。
//   4. 交通部 TDX 停車資訊 v1（OffStreet CarPark/ParkingAvailability）+
//      綠色運輸充電樁 v1（EV Station/ConnectorLiveStatus），22 縣市。
//      使用者自填 Client Id/Secret 經本機換 token（記憶體快取），不儲存、不記錄、
//      不外傳至 TDX 以外。2026-12-26 訪客模式實測可回少量資料、隨後 429 配額用盡，
//      如實回報不假造。
//   5. 地址定位：場名比對 + OpenStreetMap Nominatim（免金鑰）；門牌常查無，
//      改用地標/場名/地圖點選。未公開文件化 API 不串接。
// 費用資訊為上游費率文字原文；費用估算僅解析「元/時」等明確時費率，
// 不含月租、優惠、充電電費與現場公告差異，實際以營運單位為準。
// 上游抓取以系統 curl 子程序進行；即時資料快取 60 秒，失敗保留舊資料標 stale。
// 無即時資料（-9/缺值）一律顯示「無資料」，不當成 0 位或已滿。

#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod ai_feature;
mod ai_status;
#[allow(dead_code)]
mod pmtiles;
const INDEX: &str = include_str!("index.html");
const MANIFEST: &str = include_str!("manifest.webmanifest");
const SERVICE_WORKER: &str = include_str!("sw.js");
const OFFLINE_PAGE: &str = include_str!("offline.html");
const PWA_JS: &str = include_str!("pwa.js");
const ICON_192: &[u8] = include_bytes!("icons/icon-192.png");
const ICON_512: &[u8] = include_bytes!("icons/icon-512.png");
const ICON_MASKABLE_512: &[u8] = include_bytes!("icons/maskable-512.png");
const APPLE_TOUCH_ICON: &[u8] = include_bytes!("icons/apple-touch-icon.png");
const REALTIME_TTL_SECS: u64 = 60;
const TAIPEI_DESC_URL: &str = "https://tcgbusfs.blob.core.windows.net/blobtcmsv/TCMSV_alldesc.xml";
const TAIPEI_AVAIL_URL: &str = "https://tcgbusfs.blob.core.windows.net/blobtcmsv/TCMSV_allavailable.xml";
const NTPC_INFO_ID: &str = "B1464EF0-9C7C-4A6F-ABF7-6BDF32847E68";
const NTPC_AVAIL_ID: &str = "E09B35A5-A738-48CC-B0F5-570B67AD9C78";
const TAOYUAN_URL: &str = "https://opendata.tycg.gov.tw/api/dataset/f4cc0b12-86ac-40f9-8745-885bddc18f79/resource/0daad6e6-0632-44f5-bd25-5e1de1e9146f/download";
const TDX_BASE: &str = "https://tdx.transportdata.tw/api/basic";
const TDX_TOKEN_URL: &str = "https://tdx.transportdata.tw/auth/realms/TDXConnect/protocol/openid-connect/token";
const APP_UA: &str = "taiwan-parking-ev/1.0 (open source; contact via GitHub)";

// (dataset code, zh, en, lat, lon, keyless?)
const CITIES: &[(&str, &str, &str, f64, f64, bool)] = &[
    ("TaipeiOpen", "臺北市（開放資料・免金鑰）", "Taipei (open data, no key)", 25.033, 121.565, true),
    ("NewTaipeiOpen", "新北市（開放資料・免金鑰）", "New Taipei (open data, no key)", 25.012, 121.465, true),
    ("TaoyuanOpen", "桃園市（開放資料・免金鑰）", "Taoyuan (open data, no key)", 24.994, 121.301, true),
    ("Taipei", "臺北市（TDX 停車+充電）", "Taipei (TDX parking+EV)", 25.033, 121.565, false),
    ("NewTaipei", "新北市（TDX 停車+充電）", "New Taipei (TDX parking+EV)", 25.012, 121.465, false),
    ("Taoyuan", "桃園市（TDX 停車+充電）", "Taoyuan (TDX parking+EV)", 24.994, 121.301, false),
    ("Taichung", "臺中市（TDX 停車+充電）", "Taichung (TDX parking+EV)", 24.138, 120.686, false),
    ("Tainan", "臺南市（TDX 停車+充電）", "Tainan (TDX parking+EV)", 22.999, 120.227, false),
    ("Kaohsiung", "高雄市（TDX 停車+充電）", "Kaohsiung (TDX parking+EV)", 22.627, 120.301, false),
    ("Keelung", "基隆市（TDX 停車+充電）", "Keelung (TDX parking+EV)", 25.128, 121.742, false),
    ("Hsinchu", "新竹市（TDX 停車+充電）", "Hsinchu City (TDX parking+EV)", 24.804, 120.971, false),
    ("HsinchuCounty", "新竹縣（TDX 停車+充電）", "Hsinchu County (TDX parking+EV)", 24.839, 121.012, false),
    ("MiaoliCounty", "苗栗縣（TDX 停車+充電）", "Miaoli County (TDX parking+EV)", 24.560, 120.821, false),
    ("ChanghuaCounty", "彰化縣（TDX 停車+充電）", "Changhua County (TDX parking+EV)", 24.052, 120.516, false),
    ("NantouCounty", "南投縣（TDX 停車+充電）", "Nantou County (TDX parking+EV)", 23.961, 120.968, false),
    ("YunlinCounty", "雲林縣（TDX 停車+充電）", "Yunlin County (TDX parking+EV)", 23.709, 120.431, false),
    ("ChiayiCounty", "嘉義縣（TDX 停車+充電）", "Chiayi County (TDX parking+EV)", 23.452, 120.255, false),
    ("Chiayi", "嘉義市（TDX 停車+充電）", "Chiayi City (TDX parking+EV)", 23.480, 120.449, false),
    ("PingtungCounty", "屏東縣（TDX 停車+充電）", "Pingtung County (TDX parking+EV)", 22.551, 120.549, false),
    ("YilanCounty", "宜蘭縣（TDX 停車+充電）", "Yilan County (TDX parking+EV)", 24.702, 121.738, false),
    ("HualienCounty", "花蓮縣（TDX 停車+充電）", "Hualien County (TDX parking+EV)", 23.973, 121.601, false),
    ("TaitungCounty", "臺東縣（TDX 停車+充電）", "Taitung County (TDX parking+EV)", 22.758, 121.144, false),
    ("PenghuCounty", "澎湖縣（TDX 停車+充電）", "Penghu County (TDX parking+EV)", 23.571, 119.579, false),
    ("KinmenCounty", "金門縣（TDX 停車+充電）", "Kinmen County (TDX parking+EV)", 24.449, 118.377, false),
    ("LienchiangCounty", "連江縣（TDX 停車+充電）", "Lienchiang County (TDX parking+EV)", 26.160, 119.950, false),
];

fn city_meta(code: &str) -> Option<&'static (&'static str, &'static str, &'static str, f64, f64, bool)> {
    CITIES.iter().find(|c| c.0 == code)
}

struct County {
    code: &'static str,
    zh: &'static str,
    en: &'static str,
    dataset: &'static str,
    access: &'static [&'static str],
    official_name_zh: &'static str,
    official_name_en: &'static str,
    official_url: &'static str,
    note_zh: &'static str,
    note_en: &'static str,
}

const KEYLESS_NOTE_ZH: &str = "免金鑰即時串接縣市開放資料；充電格位數見各場，充電槍即時狀態除 TDX 外無公開即時來源時標示無資料";
const KEYLESS_NOTE_EN: &str = "Keyless realtime via city open data; charging spaces per lot, live connector status shown as no-data unless TDX provides it";
const TDX_NOTE_ZH: &str = "本平台經交通部 TDX 停車+充電 API 查詢（使用者自填金鑰、不儲存；訪客配額極低）；涵蓋範圍以各縣市上傳 TDX 之場站為準，未上傳者不在內";
const TDX_NOTE_EN: &str = "Via MOTC TDX parking+EV APIs (user-supplied key, never stored; tiny guest quota); coverage is limited to lots/stations each county uploads to TDX";

macro_rules! county {
    ($code:literal,$zh:literal,$en:literal,$ds:literal,$access:expr,$onzh:literal,$onen:literal,$url:literal,$nzh:expr,$nen:expr) => {
        County { code: $code, zh: $zh, en: $en, dataset: $ds, access: $access, official_name_zh: $onzh, official_name_en: $onen, official_url: $url, note_zh: $nzh, note_en: $nen }
    };
}

const COUNTIES: &[County] = &[
    county!("Taipei","臺北市","Taipei City","TaipeiOpen",&["keyless_realtime","tdx_key","official_site"],"臺北市停車管理工程處","Taipei Parking Management and Development Office","https://pma.gov.taipei/",KEYLESS_NOTE_ZH,KEYLESS_NOTE_EN),
    county!("NewTaipei","新北市","New Taipei City","NewTaipeiOpen",&["keyless_realtime","tdx_key","official_site"],"新北市政府交通局","New Taipei City Transportation Department","https://www.traffic.ntpc.gov.tw/",KEYLESS_NOTE_ZH,KEYLESS_NOTE_EN),
    county!("Taoyuan","桃園市","Taoyuan City","TaoyuanOpen",&["keyless_realtime","tdx_key","official_site"],"桃園市政府交通局停車資訊系統","Taoyuan parking information system","https://epark.tycg.gov.tw/",KEYLESS_NOTE_ZH,KEYLESS_NOTE_EN),
    county!("Taichung","臺中市","Taichung City","Taichung",&["tdx_key","official_site"],"臺中市政府交通局","Taichung City Transportation Bureau","https://www.traffic.taichung.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("Tainan","臺南市","Tainan City","Tainan",&["tdx_key","official_site"],"臺南市政府交通局停車管理處","Tainan parking management","https://parkweb.tainan.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("Kaohsiung","高雄市","Kaohsiung City","Kaohsiung",&["tdx_key","official_site"],"高雄市政府交通局","Kaohsiung City Transportation Bureau","https://www.tbkc.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("Keelung","基隆市","Keelung City","Keelung",&["tdx_key","official_site"],"基隆市政府交通處","Keelung City Government","https://www.klcg.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("Hsinchu","新竹市","Hsinchu City","Hsinchu",&["tdx_key","official_site"],"新竹市政府交通處","Hsinchu City Government","https://www.hccg.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("HsinchuCounty","新竹縣","Hsinchu County","HsinchuCounty",&["tdx_key","official_site"],"新竹縣政府交通旅遊處","Hsinchu County Government","https://www.hsinchu.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("MiaoliCounty","苗栗縣","Miaoli County","MiaoliCounty",&["tdx_key","official_site"],"苗栗縣政府","Miaoli County Government","https://www.miaoli.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("ChanghuaCounty","彰化縣","Changhua County","ChanghuaCounty",&["tdx_key","official_site"],"彰化縣政府","Changhua County Government","https://www.chcg.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("NantouCounty","南投縣","Nantou County","NantouCounty",&["tdx_key","official_site"],"南投縣政府","Nantou County Government","https://www.nantou.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("YunlinCounty","雲林縣","Yunlin County","YunlinCounty",&["tdx_key","official_site"],"雲林縣政府","Yunlin County Government","https://www.yunlin.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("ChiayiCounty","嘉義縣","Chiayi County","ChiayiCounty",&["tdx_key","official_site"],"嘉義縣政府","Chiayi County Government","https://www.cyhg.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("Chiayi","嘉義市","Chiayi City","Chiayi",&["tdx_key","official_site"],"嘉義市政府交通處","Chiayi City Government","https://www.chiayi.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("PingtungCounty","屏東縣","Pingtung County","PingtungCounty",&["tdx_key","official_site"],"屏東縣政府","Pingtung County Government","https://www.pthg.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("YilanCounty","宜蘭縣","Yilan County","YilanCounty",&["tdx_key","official_site"],"宜蘭縣政府","Yilan County Government","https://www.e-land.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("HualienCounty","花蓮縣","Hualien County","HualienCounty",&["tdx_key","official_site"],"花蓮縣政府","Hualien County Government","https://www.hl.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("TaitungCounty","臺東縣","Taitung County","TaitungCounty",&["tdx_key","official_site"],"臺東縣政府","Taitung County Government","https://www.taitung.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("PenghuCounty","澎湖縣","Penghu County","PenghuCounty",&["tdx_key","official_site"],"澎湖縣政府","Penghu County Government","https://www.penghu.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("KinmenCounty","金門縣","Kinmen County","KinmenCounty",&["tdx_key","official_site"],"金門縣政府","Kinmen County Government","https://www.kinmen.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
    county!("LienchiangCounty","連江縣","Lienchiang County","LienchiangCounty",&["tdx_key","official_site"],"連江縣政府","Lienchiang County Government","https://www.matsu.gov.tw/",TDX_NOTE_ZH,TDX_NOTE_EN),
];

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
struct Lot {
    id: String,
    kind: String, // "parking" | "ev"
    name_zh: String,
    name_en: String,
    district_zh: String,
    address_zh: String,
    lat: f64,
    lon: f64,
    total_car: Option<i64>,
    available_car: Option<i64>,
    total_motor: Option<i64>,
    available_motor: Option<i64>,
    charging_spaces: Option<i64>,
    ev_available: Option<i64>,
    ev_total: Option<i64>,
    fare_text: String,
    charging_rate_text: String,
    service_time: String,
    operator_text: String,
    updated_at: String,
}

#[derive(Clone)]
struct Dataset {
    city: String,
    lots: Vec<Lot>,
    fetched_at: Instant,
    source_zh: String,
    source_en: String,
    upstream_updated_at: String,
    error: Option<String>,
}

#[derive(Clone)]
struct App {
    cache: Arc<Mutex<HashMap<String, Dataset>>>,
    tokens: Arc<Mutex<HashMap<String, (String, Instant)>>>,
    geocode_cache: Arc<Mutex<HashMap<String, (Value, Instant)>>>,
    // Web Push subscriptions keyed by endpoint. Stored only, never sent to
    // (subscription framework); optionally persisted to
    // PUSH_SUBSCRIPTIONS_FILE, otherwise memory-only and lost on exit.
    push_subscriptions: Arc<Mutex<HashMap<String, Value>>>,
}

fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

fn normalize(s: &str) -> String {
    s.replace('臺', "台").to_lowercase()
}

/// TWD97 (TM2, central meridian 121E, k0=0.9999, false easting 250000) -> WGS84.
fn twd97_to_wgs84(x: f64, y: f64) -> (f64, f64) {
    let a = 6378137.0_f64;
    let f: f64 = 1.0 / 298.257222101;
    let k0: f64 = 0.9999;
    let e = (2.0 * f - f * f).sqrt();
    let dx = x - 250000.0;
    let m = y / k0;
    let mu = m / (a * (1.0 - e * e / 4.0 - 3.0 * e.powi(4) / 64.0 - 5.0 * e.powi(6) / 256.0));
    let e1 = (1.0 - (1.0 - e * e).sqrt()) / (1.0 + (1.0 - e * e).sqrt());
    let j1 = 3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0;
    let j2 = 21.0 * e1 * e1 / 16.0 - 55.0 * e1.powi(4) / 32.0;
    let j3 = 151.0 * e1.powi(3) / 96.0;
    let j4 = 1097.0 * e1.powi(4) / 512.0;
    let fp = mu + j1 * (2.0 * mu).sin() + j2 * (4.0 * mu).sin() + j3 * (6.0 * mu).sin() + j4 * (8.0 * mu).sin();
    let ep2 = e * e / (1.0 - e * e);
    let c1 = ep2 * fp.cos().powi(2);
    let t1 = fp.tan().powi(2);
    let n1 = a / (1.0 - e * e * fp.sin().powi(2)).sqrt();
    let r1 = a * (1.0 - e * e) / (1.0 - e * e * fp.sin().powi(2)).powf(1.5);
    let d = dx / (n1 * k0);
    let lat = fp - (n1 * fp.tan() / r1)
        * (d * d / 2.0 - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * ep2) * d.powi(4) / 24.0
            + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * ep2 - 3.0 * c1 * c1) * d.powi(6) / 720.0);
    let lon = (121.0_f64).to_radians()
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 8.0 * ep2 + 8.0 * c1 * c1 + 24.0 * t1 * t1) * d.powi(5) / 120.0)
            / fp.cos();
    (lat.to_degrees(), lon.to_degrees())
}

// ---------- upstream fetch via curl (credentials via stdin config only) ----------
fn curl_config_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

async fn curl_fetch(url: &str, headers: &[(&str, &str)], post_data: Option<&str>, timeout_secs: u64) -> Result<(u16, Vec<u8>), String> {
    let mut cfg = String::new();
    cfg.push_str("silent\nshow-error\nlocation\n");
    cfg.push_str(&format!("max-time = {}\n", timeout_secs));
    cfg.push_str(&format!("user-agent = \"{}\"\n", curl_config_escape(APP_UA)));
    cfg.push_str("write-out = \"\\n__HTTP_STATUS__:%{http_code}\"\n");
    for (k, v) in headers {
        cfg.push_str(&format!("header = \"{}: {}\"\n", curl_config_escape(k), curl_config_escape(v)));
    }
    if let Some(data) = post_data {
        cfg.push_str(&format!("data = \"{}\"\n", curl_config_escape(data)));
    }
    cfg.push_str(&format!("url = \"{}\"\n", curl_config_escape(url)));
    let mut child = tokio::process::Command::new("curl")
        .args(["-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes()).await;
        }
    }
    let out = child.wait_with_output().await.map_err(|e| format!("curl wait failed: {e}"))?;
    let mut body = out.stdout;
    let marker = b"\n__HTTP_STATUS__:";
    let mut status: u16 = 0;
    if let Some(pos) = body.windows(marker.len()).rposition(|w| w == marker) {
        status = String::from_utf8_lossy(&body[pos + marker.len()..]).trim().parse().unwrap_or(0);
        body.truncate(pos);
    }
    if body.is_empty() && status == 0 {
        return Err(format!("upstream empty response (curl exit {:?}): {}", out.status.code(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok((status, body))
}

async fn curl_bytes(url: &str) -> Result<Vec<u8>, String> {
    let (status, body) = curl_fetch(url, &[("Accept", "application/json, text/xml, */*")], None, 60).await?;
    if status != 200 {
        let text = String::from_utf8_lossy(&body);
        let hint = if status == 429 || status == 401 {
            " (TDX guest quota may be exhausted; supply your own TDX Client Id/Secret)"
        } else { "" };
        return Err(format!("upstream HTTP {status}{hint}: {}", text.chars().take(200).collect::<String>()));
    }
    Ok(body)
}

async fn curl_json(url: &str, headers: &[(&str, &str)]) -> Result<Value, String> {
    let (status, body) = curl_fetch(url, headers, None, 60).await?;
    if status != 200 {
        let text = String::from_utf8_lossy(&body);
        let hint = if status == 429 || status == 401 {
            " (TDX guest quota may be exhausted; supply your own TDX Client Id/Secret)"
        } else { "" };
        return Err(format!("upstream HTTP {status}{hint}: {}", text.chars().take(200).collect::<String>()));
    }
    serde_json::from_slice(&body).map_err(|e| format!("upstream json parse: {e}"))
}

fn v_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn v_f64(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
fn v_i64_opt(v: &Value, key: &str) -> Option<i64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok().or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
        _ => None,
    }
}
/// Availability semantics: -9 (and any negative) means "no data", never zero/full.
fn avail_opt(n: Option<i64>) -> Option<i64> {
    n.filter(|v| *v >= 0)
}

// ---------- minimal XML helpers (upstream feeds are flat tag lists) ----------
fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
        .replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}
fn xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(start) = block.find(&open) {
        let rest = &block[start + open.len()..];
        if let Some(end) = rest.find(&close) {
            return xml_unescape(rest[..end].trim());
        }
    }
    String::new()
}
fn xml_blocks<'a>(text: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        match after.find(&close) {
            Some(end) => {
                out.push(&after[..end]);
                rest = &after[end + close.len()..];
            }
            None => break,
        }
    }
    out
}
fn parse_i64(s: &str) -> Option<i64> {
    s.trim().parse::<i64>().ok().or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64))
}

// ---------- keyless city parsers ----------
fn parse_taipei(desc_xml: &str, avail_xml: &str) -> (Vec<Lot>, String) {
    let updated = xml_tag(avail_xml, "UPDATETIME");
    let mut avail: HashMap<String, (Option<i64>, Option<i64>)> = HashMap::new();
    for b in xml_blocks(avail_xml, "PARK") {
        let id = xml_tag(b, "ID");
        if !id.is_empty() {
            avail.insert(id, (
                avail_opt(parse_i64(&xml_tag(b, "AVAILABLECAR"))),
                avail_opt(parse_i64(&xml_tag(b, "AVAILABLEMOTOR"))),
            ));
        }
    }
    let mut lots = Vec::new();
    for b in xml_blocks(desc_xml, "PARK") {
        let id = xml_tag(b, "ID");
        if id.is_empty() { continue; }
        // EntranceCoord Xcod=lat, Ycod=lon (verified); fall back to TWD97.
        let (mut lat, mut lon) = (xml_tag(b, "Xcod").parse::<f64>().unwrap_or(0.0),
                                  xml_tag(b, "Ycod").parse::<f64>().unwrap_or(0.0));
        if lat == 0.0 || lon == 0.0 {
            let x = xml_tag(b, "TW97X").parse::<f64>().unwrap_or(0.0);
            let y = xml_tag(b, "TW97Y").parse::<f64>().unwrap_or(0.0);
            if x > 0.0 && y > 0.0 { (lat, lon) = twd97_to_wgs84(x, y); }
        }
        if lat == 0.0 || lon == 0.0 { continue; }
        let (ac, am) = avail.get(&id).cloned().unwrap_or((None, None));
        lots.push(Lot {
            id, kind: "parking".into(),
            name_zh: xml_tag(b, "NAME"), name_en: String::new(),
            district_zh: xml_tag(b, "AREA"),
            address_zh: xml_tag(b, "ADDRESS"),
            lat, lon,
            total_car: parse_i64(&xml_tag(b, "TOTALCAR")),
            available_car: ac,
            total_motor: parse_i64(&xml_tag(b, "TOTALMOTOR")),
            available_motor: am,
            charging_spaces: parse_i64(&xml_tag(b, "ChargingStation")),
            ev_available: None, // XML feed has no live connector status; never fabricate
            ev_total: parse_i64(&xml_tag(b, "ChargingStation")),
            fare_text: xml_tag(b, "PAYEX"),
            charging_rate_text: String::new(),
            service_time: xml_tag(b, "SERVICETIME"),
            operator_text: xml_tag(b, "TYPE2"),
            updated_at: updated.clone(),
        });
    }
    (lots, updated)
}

fn parse_new_taipei(info_pages: &[Value], avail_pages: &[Value]) -> Vec<Lot> {
    let mut avail: HashMap<String, Option<i64>> = HashMap::new();
    for page in avail_pages {
        if let Some(arr) = page.as_array() {
            for s in arr {
                avail.insert(v_str(s, "ID"), avail_opt(v_i64_opt(s, "AVAILABLECAR")));
            }
        }
    }
    let mut lots = Vec::new();
    for page in info_pages {
        let Some(arr) = page.as_array() else { continue };
        for s in arr {
            let x = v_f64(s, "TW97X");
            let y = v_f64(s, "TW97Y");
            if x <= 0.0 || y <= 0.0 { continue; }
            let (lat, lon) = twd97_to_wgs84(x, y);
            let id = v_str(s, "ID");
            lots.push(Lot {
                available_car: avail.get(&id).cloned().unwrap_or(None),
                id, kind: "parking".into(),
                name_zh: v_str(s, "NAME"), name_en: String::new(),
                district_zh: v_str(s, "AREA"),
                address_zh: v_str(s, "ADDRESS"),
                lat, lon,
                total_car: v_i64_opt(s, "TOTALCAR"),
                total_motor: v_i64_opt(s, "TOTALMOTOR"),
                available_motor: None,
                charging_spaces: None, // dataset has no charging field
                ev_available: None, ev_total: None,
                fare_text: v_str(s, "PAYEX"),
                charging_rate_text: String::new(),
                service_time: v_str(s, "SERVICETIME"),
                operator_text: v_str(s, "SUMMARY"),
                updated_at: String::new(),
            });
        }
    }
    lots
}

fn parse_taoyuan(xml: &str) -> (Vec<Lot>, String) {
    let updated = xml.split("updatetime=\"").nth(1)
        .and_then(|s| s.split('"').next()).unwrap_or("").to_string();
    let mut lots = Vec::new();
    for b in xml_blocks(xml, "parkingLot") {
        // Verified: wgsX holds latitude (~24.9), wgsY holds longitude (~121.3).
        let lat = xml_tag(b, "wgsX").parse::<f64>().unwrap_or(0.0);
        let lon = xml_tag(b, "wgsY").parse::<f64>().unwrap_or(0.0);
        if lat == 0.0 || lon == 0.0 { continue; }
        let charging = parse_i64(&xml_tag(b, "chargingSpaces"));
        lots.push(Lot {
            id: xml_tag(b, "parkId"), kind: "parking".into(),
            name_zh: xml_tag(b, "parkName"), name_en: String::new(),
            district_zh: xml_tag(b, "areaName"),
            address_zh: xml_tag(b, "address"),
            lat, lon,
            total_car: parse_i64(&xml_tag(b, "totalSpace")),
            available_car: avail_opt(parse_i64(&xml_tag(b, "surplusSpace"))),
            total_motor: None, available_motor: None,
            charging_spaces: charging,
            ev_available: None, ev_total: charging,
            fare_text: xml_tag(b, "payGuide"),
            charging_rate_text: String::new(),
            service_time: String::new(),
            operator_text: xml_tag(b, "introduction"),
            updated_at: updated.clone(),
        });
    }
    (lots, updated)
}

// ---------- TDX (user-supplied key, never stored) ----------
fn tdx_credentials(headers: &HeaderMap) -> (String, String) {
    let id = headers.get("x-tdx-client-id").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    let secret = headers.get("x-tdx-client-secret").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    if !id.is_empty() && !secret.is_empty() {
        return (id, secret);
    }
    (
        std::env::var("TDX_CLIENT_ID").unwrap_or_default().trim().to_string(),
        std::env::var("TDX_CLIENT_SECRET").unwrap_or_default().trim().to_string(),
    )
}

fn url_encode(s: &str) -> String {
    tw_data_utils::url_encode(s)
}

async fn tdx_token(app: &App, id: &str, secret: &str) -> Result<String, String> {
    {
        let cache = app.tokens.lock().unwrap();
        if let Some((tok, at)) = cache.get(id) {
            if at.elapsed() < Duration::from_secs(3600) {
                return Ok(tok.clone());
            }
        }
    }
    let body = format!(
        "grant_type=client_credentials&client_id={}&client_secret={}",
        url_encode(id), url_encode(secret)
    );
    let (status, resp) = curl_fetch(TDX_TOKEN_URL, &[("Content-Type", "application/x-www-form-urlencoded")], Some(&body), 30).await?;
    if status != 200 {
        return Err(format!("TDX token HTTP {status}"));
    }
    let v: Value = serde_json::from_slice(&resp).map_err(|e| format!("TDX token json: {e}"))?;
    let tok = v_str(&v, "access_token");
    if tok.is_empty() {
        return Err("TDX token response has no access_token".to_string());
    }
    app.tokens.lock().unwrap().insert(id.to_string(), (tok.clone(), Instant::now()));
    Ok(tok)
}

async fn tdx_get(app: &App, headers: &HeaderMap, path: &str) -> Result<Value, String> {
    let (id, secret) = tdx_credentials(headers);
    let url = format!("{TDX_BASE}{path}");
    if id.is_empty() || secret.is_empty() {
        // Guest mode: tiny quota, honest error when exhausted.
        return curl_json(&url, &[("Accept", "application/json")]).await;
    }
    let tok = tdx_token(app, &id, &secret).await?;
    let auth = format!("Bearer {tok}");
    curl_json(&url, &[("Accept", "application/json"), ("Authorization", &auth)]).await
}

fn zh_tw_name(v: &Value, key: &str) -> String {
    v.get(key).map(|n| v_str(n, "Zh_tw")).unwrap_or_default()
}

/// Connector type codes per MOTC EV standard (common values; unknown kept numeric).
fn connector_type_name(code: i64) -> &'static str {
    match code {
        1 => "CCS1", 2 => "CCS2", 3 => "CHAdeMO", 4 => "Tesla TPC",
        5 => "J1772 (Type1 AC)", 6 => "Type2 AC", 7 => "GB/T DC", 8 => "GB/T AC",
        _ => "other/unknown",
    }
}

fn parse_tdx_parking(carparks: &Value, availability: &Value) -> Vec<Lot> {
    let mut avail: HashMap<String, (Option<i64>, Option<i64>, String)> = HashMap::new();
    if let Some(arr) = availability.get("ParkingAvailabilities").and_then(|v| v.as_array()) {
        for s in arr {
            avail.insert(v_str(s, "CarParkID"), (
                avail_opt(v_i64_opt(s, "AvailableSpaces")),
                v_i64_opt(s, "TotalSpaces"),
                v_str(s, "DataCollectTime"),
            ));
        }
    }
    let mut lots = Vec::new();
    if let Some(arr) = carparks.get("CarParks").and_then(|v| v.as_array()) {
        for s in arr {
            let pos = s.get("CarParkPosition").cloned().unwrap_or(Value::Null);
            let lat = v_f64(&pos, "PositionLat");
            let lon = v_f64(&pos, "PositionLon");
            if lat == 0.0 || lon == 0.0 { continue; }
            let id = v_str(s, "CarParkID");
            let (ac, total, collect) = avail.get(&id).cloned().unwrap_or((None, None, String::new()));
            let ev = v_i64_opt(s, "EVRechargingAvailable").map(|v| if v == 1 { -1 } else { 0 });
            lots.push(Lot {
                id, kind: "parking".into(),
                name_zh: zh_tw_name(s, "CarParkName"), name_en: String::new(),
                district_zh: String::new(),
                address_zh: v_str(s, "Address"),
                lat, lon,
                total_car: total, available_car: ac,
                total_motor: None, available_motor: None,
                // TDX CarPark only flags EV availability (1/0), no count: -1 sentinel -> null in output via ev flag text
                charging_spaces: ev.filter(|v| *v >= 0),
                ev_available: None, ev_total: None,
                fare_text: v_str(s, "FareDescription"),
                charging_rate_text: if ev == Some(-1) { "有充電設施（TDX 僅標示有無，無格位數）".into() } else { String::new() },
                service_time: String::new(),
                operator_text: v_str(s, "Description"),
                updated_at: collect,
            });
        }
    }
    lots
}

fn parse_tdx_ev(stations: &Value, live: &Value) -> Vec<Lot> {
    // Live connector status: 1=available/idle per MOTC standard variants;
    // count status 1 as available, others as occupied/unknown, keep total.
    let mut live_map: HashMap<String, (i64, i64)> = HashMap::new();
    if let Some(arr) = live.get("LiveStatuses").and_then(|v| v.as_array()) {
        for s in arr {
            let sid = v_str(s, "StationID");
            let status = v_i64_opt(s, "ConnectorStatus").unwrap_or(-1);
            let e = live_map.entry(sid).or_insert((0, 0));
            e.1 += 1;
            if status == 1 { e.0 += 1; }
        }
    }
    let mut lots = Vec::new();
    if let Some(arr) = stations.get("Stations").and_then(|v| v.as_array()) {
        for s in arr {
            let lat = v_f64(s, "PositionLat");
            let lon = v_f64(s, "PositionLon");
            if lat == 0.0 || lon == 0.0 { continue; }
            let id = v_str(s, "StationID");
            let mut connectors = String::new();
            if let Some(cs) = s.get("Connectors").and_then(|v| v.as_array()) {
                let parts: Vec<String> = cs.iter().map(|c| {
                    format!("{} x{}", connector_type_name(v_i64_opt(c, "Type").unwrap_or(0)),
                            v_i64_opt(c, "Quantity").unwrap_or(0))
                }).collect();
                connectors = parts.join(", ");
            }
            let (ev_avail, ev_live_total) = live_map.get(&id).cloned()
                .map(|(a, t)| (Some(a), Some(t))).unwrap_or((None, None));
            let address = s.get("Location").and_then(|l| l.get("Place"))
                .map(|p| v_str(p, "POI")).unwrap_or_default();
            lots.push(Lot {
                id, kind: "ev".into(),
                name_zh: zh_tw_name(s, "StationName"), name_en: String::new(),
                district_zh: String::new(),
                address_zh: address,
                lat, lon,
                total_car: None, available_car: None,
                total_motor: None, available_motor: None,
                charging_spaces: v_i64_opt(s, "ChargingPoints").or_else(|| v_i64_opt(s, "Spaces")),
                ev_available: ev_avail,
                ev_total: ev_live_total.or_else(|| v_i64_opt(s, "ChargingPoints")),
                fare_text: v_str(s, "ParkingRate"),
                charging_rate_text: {
                    let r = v_str(s, "ChargingRate");
                    if connectors.is_empty() { r } else if r.is_empty() { connectors } else { format!("{r} | {connectors}") }
                },
                service_time: v_str(s, "ServiceTime"),
                operator_text: v_str(s, "Description"),
                updated_at: v_str(stations, "UpdateTime"),
            });
        }
    }
    lots
}

// ---------- dataset fetching + cache ----------
async fn fetch_dataset(app: &App, headers: &HeaderMap, city: &str) -> Result<Dataset, String> {
    let meta = city_meta(city).ok_or_else(|| format!("unknown city dataset: {city}"))?;
    let (lots, source_zh, source_en, upstream_updated_at) = match city {
        "TaipeiOpen" => {
            let desc = String::from_utf8_lossy(&curl_bytes(TAIPEI_DESC_URL).await?).to_string();
            let avail = String::from_utf8_lossy(&curl_bytes(TAIPEI_AVAIL_URL).await?).to_string();
            let (lots, upd) = parse_taipei(&desc, &avail);
            (lots, "臺北市停車場資訊（停管處 XML，免金鑰）".into(),
             "Taipei parking open data (XML, no key)".into(), upd)
        }
        "NewTaipeiOpen" => {
            let mut info = Vec::new();
            let mut avail = Vec::new();
            for page in 0..4 {
                let v = curl_json(&format!("https://data.ntpc.gov.tw/api/datasets/{NTPC_INFO_ID}/json?page={page}&size=1000"), &[("Accept", "application/json")]).await?;
                let n = v.as_array().map(|a| a.len()).unwrap_or(0);
                info.push(v);
                if n < 1000 { break; }
            }
            for page in 0..4 {
                let v = curl_json(&format!("https://data.ntpc.gov.tw/api/datasets/{NTPC_AVAIL_ID}/json?page={page}&size=1000"), &[("Accept", "application/json")]).await?;
                let n = v.as_array().map(|a| a.len()).unwrap_or(0);
                avail.push(v);
                if n < 1000 { break; }
            }
            (parse_new_taipei(&info, &avail),
             "新北市路外公共停車場資訊＋即時賸餘車位（免金鑰）".into(),
             "New Taipei off-street parking + realtime spaces (no key)".into(), String::new())
        }
        "TaoyuanOpen" => {
            let xml = String::from_utf8_lossy(&curl_bytes(TAOYUAN_URL).await?).to_string();
            let (lots, upd) = parse_taoyuan(&xml);
            (lots, "桃園市路外停車資訊（免金鑰）".into(),
             "Taoyuan off-street parking open data (no key)".into(), upd)
        }
        tdx_city => {
            let carparks = tdx_get(app, headers,
                &format!("/v1/Parking/OffStreet/CarPark/City/{tdx_city}?$format=JSON")).await?;
            let availability = tdx_get(app, headers,
                &format!("/v1/Parking/OffStreet/ParkingAvailability/City/{tdx_city}?$format=JSON")).await
                .unwrap_or(Value::Null);
            let mut lots = parse_tdx_parking(&carparks, &availability);
            let upd = v_str(&availability, "UpdateTime");
            // EV stations are best-effort: parking must not fail because EV quota ran out.
            match tdx_get(app, headers, &format!("/v1/EV/Station/City/{tdx_city}?$format=JSON")).await {
                Ok(stations) => {
                    let live = tdx_get(app, headers,
                        &format!("/v1/EV/ConnectorLiveStatus/City/{tdx_city}?$format=JSON")).await
                        .unwrap_or(Value::Null);
                    lots.extend(parse_tdx_ev(&stations, &live));
                }
                Err(e) => {
                    eprintln!("TDX EV station fetch failed for {tdx_city}: {e}");
                }
            }
            (lots, format!("交通部 TDX 停車+充電（{}）", meta.1),
             format!("MOTC TDX parking+EV ({})", meta.2), upd)
        }
    };
    if lots.is_empty() {
        return Err(format!("upstream returned no lots for {city}"));
    }
    Ok(Dataset {
        city: city.to_string(), lots, fetched_at: Instant::now(),
        source_zh, source_en, upstream_updated_at, error: None,
    })
}

async fn get_dataset(app: &App, headers: &HeaderMap, city: &str) -> Result<Dataset, String> {
    {
        let cache = app.cache.lock().unwrap();
        if let Some(ds) = cache.get(city) {
            if ds.fetched_at.elapsed() < Duration::from_secs(REALTIME_TTL_SECS) {
                return Ok(ds.clone());
            }
        }
    }
    match fetch_dataset(app, headers, city).await {
        Ok(ds) => {
            app.cache.lock().unwrap().insert(city.to_string(), ds.clone());
            Ok(ds)
        }
        Err(e) => {
            // Keep stale data, honestly labelled, instead of claiming "no spaces".
            let cache = app.cache.lock().unwrap();
            if let Some(ds) = cache.get(city) {
                let mut stale = ds.clone();
                stale.error = Some(e);
                return Ok(stale);
            }
            Err(e)
        }
    }
}

fn lot_json(l: &Lot) -> Value {
    json!({
        "id": l.id, "kind": l.kind,
        "name_zh": l.name_zh, "name_en": l.name_en,
        "district_zh": l.district_zh, "address_zh": l.address_zh,
        "lat": l.lat, "lon": l.lon,
        "total_car": l.total_car, "available_car": l.available_car,
        "total_motor": l.total_motor, "available_motor": l.available_motor,
        "charging_spaces": l.charging_spaces,
        "ev_available": l.ev_available, "ev_total": l.ev_total,
        "has_ev": l.kind == "ev" || l.charging_spaces.map(|v| v > 0).unwrap_or(false)
            || l.charging_rate_text.contains("有充電設施"),
        "fare_text": l.fare_text, "charging_rate_text": l.charging_rate_text,
        "service_time": l.service_time, "operator_text": l.operator_text,
        "updated_at": l.updated_at,
        "hourly_rate_twd": parse_hourly_rate(&l.fare_text),
        "maps_url": format!("https://www.google.com/maps/search/?api=1&query={},{}", l.lat, l.lon),
    })
}

/// Parse an explicit hourly parking rate from upstream fare text.
/// Returns None when no clear 元/時 (or 元/小時, /時) pattern exists; never guesses.
fn parse_hourly_rate(text: &str) -> Option<f64> {
    let t = text.replace(',', "");
    // patterns: "40元/時", "40元/小時", "小型車-臨停:40/時", "每小時50元", "50元每小時"
    for pat in ["元/小時", "元/時", "/時"] {
        let mut search_from = 0;
        while let Some(pos) = t[search_from..].find(pat) {
            let idx = search_from + pos;
            let before: String = t[..idx].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let num: String = before.chars().rev().collect();
            if let Ok(v) = num.parse::<f64>() {
                if v > 0.0 && v <= 1000.0 { return Some(v); }
            }
            search_from = idx + pat.len();
        }
    }
    // "小型車計時20元" (New Taipei style): hourly billing explicitly stated.
    if let Some(pos) = t.find("計時") {
        let after = &t[pos + "計時".len()..];
        let num: String = after.chars().skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if after.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').starts_with('元') {
            if let Ok(v) = num.parse::<f64>() {
                if v > 0.0 && v <= 1000.0 { return Some(v); }
            }
        }
    }
    for pat in ["每小時", "每1小時"] {
        if let Some(pos) = t.find(pat) {
            let after = &t[pos + pat.len()..];
            let num: String = after.chars().skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if let Ok(v) = num.parse::<f64>() {
                if v > 0.0 && v <= 1000.0 { return Some(v); }
            }
        }
    }
    None
}

#[derive(Deserialize, Default)]
struct CityQuery {
    city: Option<String>,
    q: Option<String>,
    id: Option<String>,
    kind: Option<String>,
    only_available: Option<String>,
    only_ev: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    radius: Option<f64>,
    limit: Option<usize>,
    hours: Option<f64>,
    kwh: Option<f64>,
    rate_per_kwh: Option<f64>,
}

fn query_city(q: &CityQuery) -> String {
    q.city.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "TaipeiOpen".to_string())
}
fn truthy(s: &Option<String>) -> bool {
    matches!(s.as_deref(), Some("1") | Some("true") | Some("yes"))
}

fn err_response(status: StatusCode, msg: String) -> Response {
    (status, Json(json!({"ok": false, "error": msg}))).into_response()
}

fn dataset_meta(ds: &Dataset) -> Value {
    let parking = ds.lots.iter().filter(|l| l.kind == "parking").count();
    let ev = ds.lots.iter().filter(|l| l.kind == "ev").count();
    let with_avail = ds.lots.iter().filter(|l| l.available_car.is_some()).count();
    let with_ev = ds.lots.iter().filter(|l| l.kind == "ev"
        || l.charging_spaces.map(|v| v > 0).unwrap_or(false)).count();
    json!({
        "city": ds.city,
        "source_zh": ds.source_zh, "source_en": ds.source_en,
        "upstream_updated_at": ds.upstream_updated_at,
        "stale": ds.error.is_some(),
        "error": ds.error,
        "count": ds.lots.len(),
        "parking_count": parking, "ev_count": ev,
        "with_realtime_spaces": with_avail,
        "with_charging": with_ev,
        "total_available_car": ds.lots.iter().filter_map(|l| l.available_car).sum::<i64>(),
    })
}

async fn health() -> Json<Value> {
    Json(json!({"ok": true, "service": "taiwan-parking-ev", "version": env!("CARGO_PKG_VERSION"), "port": 8926,
        "pwa": true, "push_enabled": vapid_public_key().is_some()}))
}

// ---------- PWA assets + Web Push subscription framework ----------
// Honest states: without a valid VAPID_PUBLIC_KEY env var, push reports
// cannot_judge / not enabled and no delivery is ever faked. Subscriptions
// are stored (memory, or PUSH_SUBSCRIPTIONS_FILE when set) but this server
// does not send pushes yet.

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = input.bytes().filter(|b| *b != b'=').collect();
    if bytes.is_empty() || bytes.len() % 4 == 1 { return None; }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4 + 3);
    for chunk in bytes.chunks(4) {
        let mut acc: u32 = 0;
        for (i, b) in chunk.iter().enumerate() {
            acc |= val(*b)? << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 { out.push((acc >> 8) as u8); }
        if chunk.len() > 3 { out.push(acc as u8); }
    }
    Some(out)
}

/// A VAPID public key is a base64url uncompressed P-256 point (65 bytes,
/// first byte 0x04). Anything else is treated as not configured.
fn valid_vapid_public_key(key: &str) -> bool {
    match base64url_decode(key.trim()) {
        Some(raw) => raw.len() == 65 && raw[0] == 0x04,
        None => false,
    }
}

fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY").ok()
        .map(|v| v.trim().to_string())
        .filter(|v| valid_vapid_public_key(v))
}

fn push_storage_mode() -> &'static str {
    if std::env::var("PUSH_SUBSCRIPTIONS_FILE").map(|v| !v.trim().is_empty()).unwrap_or(false) {
        "file"
    } else {
        "memory"
    }
}

fn load_push_subscriptions() -> HashMap<String, Value> {
    let mut map = HashMap::new();
    if let Ok(path) = std::env::var("PUSH_SUBSCRIPTIONS_FILE") {
        let path = path.trim();
        if !path.is_empty() {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(&text) {
                    for row in rows {
                        if let Ok(endpoint) = validate_subscription(&row) {
                            map.insert(endpoint, row);
                        }
                    }
                }
            }
        }
    }
    map
}

fn persist_push_subscriptions(map: &HashMap<String, Value>) {
    if let Ok(path) = std::env::var("PUSH_SUBSCRIPTIONS_FILE") {
        let path = path.trim();
        if path.is_empty() { return; }
        let rows: Vec<Value> = map.values().cloned().collect();
        let tmp = format!("{path}.tmp");
        if std::fs::write(&tmp, Value::Array(rows).to_string()).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// Validate a PushSubscription JSON body; returns its endpoint.
fn validate_subscription(body: &Value) -> Result<String, String> {
    let endpoint = body.get("endpoint").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let https = endpoint.starts_with("https://") && endpoint.len() > "https://".len() + 3;
    let loopback = endpoint.starts_with("http://127.0.0.1") || endpoint.starts_with("http://localhost");
    if !https && !loopback {
        return Err("endpoint must be an https URL".into());
    }
    let keys = body.get("keys").ok_or("keys.p256dh and keys.auth are required")?;
    for name in ["p256dh", "auth"] {
        let v = keys.get(name).and_then(Value::as_str).unwrap_or("").trim();
        if v.is_empty() || base64url_decode(v).is_none() {
            return Err(format!("keys.{name} must be non-empty base64url"));
        }
    }
    Ok(endpoint)
}

async fn push_config_api(State(app): State<App>) -> Json<Value> {
    let key = vapid_public_key();
    let enabled = key.is_some();
    Json(json!({
        "ok": true,
        "enabled": enabled,
        "status": if enabled { "enabled" } else { "cannot_judge" },
        "vapid_public_key": key,
        "subscriptions_count": app.push_subscriptions.lock().unwrap().len(),
        "storage": push_storage_mode(),
        "sends_pushes": false,
        "message_zh": if enabled {
            "伺服器已設定 VAPID_PUBLIC_KEY，可訂閱；目前僅儲存訂閱，伺服器尚未外送推播"
        } else {
            "推播未啟用（cannot_judge）：伺服器未設定有效的 VAPID_PUBLIC_KEY，不會假造推播成功"
        },
        "message_en": if enabled {
            "VAPID_PUBLIC_KEY is configured; subscriptions are stored only, the server does not send pushes yet"
        } else {
            "Push not enabled (cannot_judge): no valid VAPID_PUBLIC_KEY on the server; no delivery is faked"
        },
    }))
}

async fn push_subscribe_api(State(app): State<App>, Json(body): Json<Value>) -> Response {
    let endpoint = match validate_subscription(&body) {
        Ok(v) => v,
        Err(e) => return err_response(StatusCode::BAD_REQUEST, e),
    };
    {
        let mut map = app.push_subscriptions.lock().unwrap();
        map.insert(endpoint, body);
        persist_push_subscriptions(&map);
    }
    let enabled = vapid_public_key().is_some();
    Json(json!({
        "ok": true,
        "stored": true,
        "delivered": false,
        "push_enabled": enabled,
        "status": if enabled { "stored_not_sent" } else { "cannot_judge" },
        "storage": push_storage_mode(),
        "message_zh": if enabled {
            "訂閱已儲存；目前僅為訂閱框架，伺服器尚未外送推播（未送達任何通知）"
        } else {
            "訂閱已儲存，但推播未啟用（cannot_judge）：伺服器未設定 VAPID_PUBLIC_KEY，不會外送或假造成功"
        },
        "message_en": if enabled {
            "Subscription stored; framework only, the server does not send pushes yet (nothing delivered)"
        } else {
            "Subscription stored, but push is not enabled (cannot_judge): no VAPID_PUBLIC_KEY; nothing is sent or faked"
        },
    })).into_response()
}

async fn push_unsubscribe_api(State(app): State<App>, Json(body): Json<Value>) -> Response {
    let endpoint = body.get("endpoint").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if endpoint.is_empty() {
        return err_response(StatusCode::BAD_REQUEST, "endpoint is required".into());
    }
    let removed = {
        let mut map = app.push_subscriptions.lock().unwrap();
        let removed = map.remove(&endpoint).is_some();
        if removed { persist_push_subscriptions(&map); }
        removed
    };
    Json(json!({"ok": true, "removed": removed,
        "message_zh": "已移除訂閱（若存在）", "message_en": "Subscription removed if it existed"})).into_response()
}

async fn manifest_asset() -> Response {
    ([(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
      (header::CACHE_CONTROL, "public, max-age=3600")], MANIFEST).into_response()
}

async fn service_worker_asset() -> Response {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
      (header::CACHE_CONTROL, "no-cache"),
      (header::HeaderName::from_static("service-worker-allowed"), "/")],
     SERVICE_WORKER).into_response()
}

async fn offline_asset() -> Response {
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8"),
      (header::CACHE_CONTROL, "no-cache")], OFFLINE_PAGE).into_response()
}

async fn pwa_js_asset() -> Response {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
      (header::CACHE_CONTROL, "no-cache")], PWA_JS).into_response()
}

fn png_asset(bytes: &'static [u8]) -> Response {
    ([(header::CONTENT_TYPE, "image/png"),
      (header::CACHE_CONTROL, "public, max-age=86400")], bytes).into_response()
}

async fn cities_api() -> Json<Value> {
    let cities: Vec<Value> = CITIES.iter().map(|c| json!({
        "code": c.0, "name_zh": c.1, "name_en": c.2,
        "lat": c.3, "lon": c.4, "keyless": c.5,
    })).collect();
    Json(json!({"ok": true, "cities": cities}))
}

async fn directory_api() -> Json<Value> {
    let counties: Vec<Value> = COUNTIES.iter().map(|c| json!({
        "code": c.code, "name_zh": c.zh, "name_en": c.en,
        "dataset": c.dataset, "access": c.access,
        "official_name_zh": c.official_name_zh, "official_name_en": c.official_name_en,
        "official_url": c.official_url,
        "note_zh": c.note_zh, "note_en": c.note_en,
        "tdx_apply_url": "https://tdx.transportdata.tw/",
    })).collect();
    Json(json!({"ok": true, "count": counties.len(), "counties": counties}))
}

async fn sources_api() -> Json<Value> {
    Json(json!({
        "ok": true,
        "verified_on": "2026-12-26",
        "sources": [
            {"name_zh": "臺北市停車場資訊（停管處 XML）", "name_en": "Taipei parking (XML)",
             "url": TAIPEI_AVAIL_URL, "key": "none",
             "verified": "200; desc 1791 lots, availability 1174 lots (101 with -9 no-data), 688 lots with charging spaces; JSON variant frozen at 2026-10-19 so XML is used; XML has no live connector status"},
            {"name_zh": "新北市路外公共停車場資訊＋即時賸餘車位", "name_en": "New Taipei off-street parking + realtime",
             "url": format!("https://data.ntpc.gov.tw/api/datasets/{NTPC_AVAIL_ID}/json"), "key": "none",
             "verified": "200; 1333 info + 1333 availability rows (921 with -9 no-data); TWD97 coords; no charging field"},
            {"name_zh": "桃園市路外停車資訊", "name_en": "Taoyuan off-street parking",
             "url": TAOYUAN_URL, "key": "none",
             "verified": "200; 252 lots with total/surplus/chargingSpaces/payGuide; wgsX=lat, wgsY=lon"},
            {"name_zh": "交通部 TDX 停車資訊 v1 + 充電樁 v1", "name_en": "MOTC TDX Parking v1 + EV v1",
             "url": "https://tdx.transportdata.tw/api/basic/v1/Parking/OffStreet/CarPark/City/{City}",
             "key": "user-supplied Client Id/Secret (never stored); guest quota tiny",
             "verified": "2026-12-26 guest mode returned sample CarPark/ParkingAvailability/EV Station/ConnectorLiveStatus rows, then HTTP 429 quota exhausted"},
            {"name_zh": "OpenStreetMap Nominatim 地址定位", "name_en": "OSM Nominatim geocoding",
             "url": "https://nominatim.openstreetmap.org", "key": "none",
             "verified": "landmarks/lot names geocode; house-number addresses often not found"},
        ],
        "tdx_key_handling_zh": "使用者自填金鑰只保存在頁面記憶體，經本機服務換 token（記憶體快取），不儲存、不記錄、不傳往 TDX 以外；亦可使用環境變數 TDX_CLIENT_ID/TDX_CLIENT_SECRET",
        "tdx_key_handling_en": "User-supplied keys live only in page memory; the local service exchanges them for a token cached in memory only. Never stored, logged, or sent anywhere except TDX. Env vars TDX_CLIENT_ID/TDX_CLIENT_SECRET also supported",
    }))
}

async fn summary_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => Json(json!({"ok": true, "summary": dataset_meta(&ds)})).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

fn filter_lots<'a>(ds: &'a Dataset, q: &CityQuery) -> Vec<&'a Lot> {
    let needle = normalize(q.q.as_deref().unwrap_or("").trim());
    ds.lots.iter().filter(|l| {
        if let Some(kind) = q.kind.as_deref() {
            if kind == "parking" && l.kind != "parking" { return false; }
            if kind == "ev" && !(l.kind == "ev" || l.charging_spaces.map(|v| v > 0).unwrap_or(false)) { return false; }
        }
        if truthy(&q.only_available) && !(l.available_car.map(|v| v > 0).unwrap_or(false)
            || l.ev_available.map(|v| v > 0).unwrap_or(false)) { return false; }
        if truthy(&q.only_ev) && !(l.kind == "ev" || l.charging_spaces.map(|v| v > 0).unwrap_or(false)) { return false; }
        if !needle.is_empty() {
            let hay = normalize(&format!("{} {} {} {} {}", l.name_zh, l.district_zh, l.address_zh, l.id, l.operator_text));
            if !hay.contains(&needle) { return false; }
        }
        true
    }).collect()
}

async fn lots_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let limit = q.limit.unwrap_or(2000).min(5000);
            let lots: Vec<Value> = filter_lots(&ds, &q).into_iter().take(limit).map(lot_json).collect();
            Json(json!({"ok": true, "meta": dataset_meta(&ds), "count": lots.len(), "lots": lots})).into_response()
        }
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

async fn lot_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    let id = q.id.clone().unwrap_or_default();
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => match ds.lots.iter().find(|l| l.id == id) {
            Some(l) => Json(json!({"ok": true, "meta": dataset_meta(&ds), "lot": lot_json(l)})).into_response(),
            None => err_response(StatusCode::NOT_FOUND, format!("lot not found: {id}")),
        },
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

fn nearby_lots(ds: &Dataset, lat: f64, lon: f64, radius: f64, q: &CityQuery) -> Vec<Value> {
    let mut rows: Vec<(f64, &Lot)> = filter_lots(ds, &CityQuery {
        kind: q.kind.clone(), only_available: q.only_available.clone(),
        only_ev: q.only_ev.clone(), ..Default::default()
    }).into_iter()
        .map(|l| (haversine_m(lat, lon, l.lat, l.lon), l))
        .filter(|(d, _)| *d <= radius)
        .collect();
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    rows.into_iter().take(100).map(|(d, l)| {
        let mut v = lot_json(l);
        v["distance_m"] = json!(d.round());
        v["walk_minutes_est"] = json!(((d * 1.2) / 80.0).round());
        v
    }).collect()
}

async fn nearby_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    let (Some(lat), Some(lon)) = (q.lat, q.lon) else {
        return err_response(StatusCode::BAD_REQUEST, "lat and lon are required".into());
    };
    let radius = q.radius.unwrap_or(1000.0).clamp(50.0, 20000.0);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let lots = nearby_lots(&ds, lat, lon, radius, &q);
            Json(json!({"ok": true, "meta": dataset_meta(&ds),
                        "center": {"lat": lat, "lon": lon}, "radius_m": radius,
                        "count": lots.len(), "lots": lots})).into_response()
        }
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

async fn geocode(app: &App, city: &str, query: &str) -> Result<Value, String> {
    let cache_key = format!("{city}|{}", normalize(query));
    {
        let cache = app.geocode_cache.lock().unwrap();
        if let Some((v, at)) = cache.get(&cache_key) {
            if at.elapsed() < Duration::from_secs(3600) {
                return Ok(v.clone());
            }
        }
    }
    // 1) match a lot name/address in the current dataset first (offline-friendly)
    let headers = HeaderMap::new();
    if let Ok(ds) = get_dataset(app, &headers, city).await {
        let needle = normalize(query.trim());
        if !needle.is_empty() {
            if let Some(l) = ds.lots.iter().find(|l| normalize(&l.name_zh).contains(&needle)
                || normalize(&l.address_zh).contains(&needle)) {
                let v = json!({"lat": l.lat, "lon": l.lon,
                               "label": format!("{} {}", l.name_zh, l.address_zh),
                               "source": "lot_match"});
                app.geocode_cache.lock().unwrap().insert(cache_key, (v.clone(), Instant::now()));
                return Ok(v);
            }
        }
    }
    // 2) Nominatim (Taiwan-bounded)
    let url = format!(
        "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=1&countrycodes=tw&q={}",
        url_encode(query)
    );
    let v = curl_json(&url, &[("Accept", "application/json")]).await?;
    let first = v.as_array().and_then(|a| a.first()).cloned()
        .ok_or_else(|| "address not found; try a landmark, lot name, or map click".to_string())?;
    let out = json!({
        "lat": v_str(&first, "lat").parse::<f64>().unwrap_or(0.0),
        "lon": v_str(&first, "lon").parse::<f64>().unwrap_or(0.0),
        "label": v_str(&first, "display_name"),
        "source": "nominatim",
    });
    if out["lat"].as_f64().unwrap_or(0.0) == 0.0 {
        return Err("address not found; try a landmark, lot name, or map click".into());
    }
    app.geocode_cache.lock().unwrap().insert(cache_key, (out.clone(), Instant::now()));
    Ok(out)
}

async fn geocode_api(State(app): State<App>, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    let query = q.q.clone().unwrap_or_default();
    if query.trim().is_empty() {
        return err_response(StatusCode::BAD_REQUEST, "q is required".into());
    }
    match geocode(&app, &city, &query).await {
        Ok(v) => Json(json!({"ok": true, "result": v})).into_response(),
        Err(e) => err_response(StatusCode::NOT_FOUND, e),
    }
}

async fn nearby_address_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    let query = q.q.clone().unwrap_or_default();
    if query.trim().is_empty() {
        return err_response(StatusCode::BAD_REQUEST, "q is required".into());
    }
    let geo = match geocode(&app, &city, &query).await {
        Ok(v) => v,
        Err(e) => return err_response(StatusCode::NOT_FOUND, e),
    };
    let lat = geo["lat"].as_f64().unwrap_or(0.0);
    let lon = geo["lon"].as_f64().unwrap_or(0.0);
    let radius = q.radius.unwrap_or(1000.0).clamp(50.0, 20000.0);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let lots = nearby_lots(&ds, lat, lon, radius, &q);
            Json(json!({"ok": true, "meta": dataset_meta(&ds), "geocode": geo,
                        "radius_m": radius, "count": lots.len(), "lots": lots})).into_response()
        }
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

/// Fee estimate: parking hours x parsed hourly rate (+ optional EV kWh x rate).
/// Honest: returns null estimate when the fare text has no clear hourly rate.
async fn fee_estimate_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    let hours = q.hours.unwrap_or(1.0).clamp(0.0, 24.0 * 30.0);
    let kwh = q.kwh.unwrap_or(0.0).clamp(0.0, 500.0);
    let rate_per_kwh = q.rate_per_kwh;
    let mut fare_text = String::new();
    let mut hourly: Option<f64> = None;
    if let Some(id) = q.id.as_deref().filter(|s| !s.is_empty()) {
        match get_dataset(&app, &headers, &city).await {
            Ok(ds) => match ds.lots.iter().find(|l| l.id == id) {
                Some(l) => { fare_text = l.fare_text.clone(); hourly = parse_hourly_rate(&l.fare_text); }
                None => return err_response(StatusCode::NOT_FOUND, format!("lot not found: {id}")),
            },
            Err(e) => return err_response(StatusCode::BAD_GATEWAY, e),
        }
    }
    let parking_est = hourly.map(|r| (r * hours).round());
    let charging_est = match (kwh > 0.0, rate_per_kwh) {
        (true, Some(r)) => Some((kwh * r).round()),
        _ => None,
    };
    let total = match (parking_est, charging_est) {
        (Some(p), Some(c)) => Some(p + c),
        (Some(p), None) if kwh == 0.0 => Some(p),
        (None, Some(c)) if hours == 0.0 => Some(c),
        _ => None,
    };
    Json(json!({
        "ok": true, "city": city, "id": q.id, "hours": hours, "kwh": kwh,
        "fare_text": fare_text, "hourly_rate_twd": hourly,
        "parking_estimate_twd": parking_est,
        "charging_estimate_twd": charging_est,
        "total_estimate_twd": total,
        "note_zh": "估算僅以費率文字中明確的每小時費率乘以時數（未含月租、優惠、累進/上限、充電電費差異）；無明確時費率時不估算。實際以營運單位公告與現場為準",
        "note_en": "Estimate multiplies an explicit hourly rate parsed from the fare text by hours (excludes monthly passes, discounts, progressive/capped pricing, charging price differences); no estimate when no clear hourly rate exists. Operator announcements prevail",
    })).into_response()
}

#[derive(Deserialize, Default)]
struct TdxCheckBody {
    client_id: Option<String>,
    client_secret: Option<String>,
}

async fn tdx_check_api(State(app): State<App>, headers: HeaderMap, body: Option<Json<TdxCheckBody>>) -> Response {
    let (mut id, mut secret) = tdx_credentials(&headers);
    if let Some(Json(b)) = body {
        if let Some(v) = b.client_id.filter(|s| !s.trim().is_empty()) { id = v.trim().to_string(); }
        if let Some(v) = b.client_secret.filter(|s| !s.trim().is_empty()) { secret = v.trim().to_string(); }
    }
    if id.is_empty() || secret.is_empty() {
        return Json(json!({"ok": false, "mode": "guest",
            "message_zh": "未填金鑰：訪客模式配額極低，可能回 429；請至 TDX 申請免費金鑰後自填（不儲存）",
            "message_en": "No key supplied: guest quota is tiny and may return 429; apply for a free TDX key and enter it (never stored)",
            "apply_url": "https://tdx.transportdata.tw/"})).into_response();
    }
    match tdx_token(&app, &id, &secret).await {
        Ok(_) => Json(json!({"ok": true, "mode": "key",
            "message_zh": "TDX 金鑰驗證成功（token 僅快取於記憶體）",
            "message_en": "TDX key verified (token cached in memory only)"})).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

async fn export_geojson(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let features: Vec<Value> = filter_lots(&ds, &q).into_iter().map(|l| json!({
                "type": "Feature",
                "geometry": {"type": "Point", "coordinates": [l.lon, l.lat]},
                "properties": lot_json(l),
            })).collect();
            let body = json!({"type": "FeatureCollection", "features": features}).to_string();
            ([(header::CONTENT_TYPE, "application/geo+json; charset=utf-8")], body).into_response()
        }
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

fn csv_escape(s: &str) -> String {
    tw_data_utils::csv_escape(s)
}

async fn export_csv(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let city = query_city(&q);
    match get_dataset(&app, &headers, &city).await {
        Ok(ds) => {
            let mut out = String::from("id,kind,name_zh,district_zh,address_zh,lat,lon,total_car,available_car,charging_spaces,ev_available,ev_total,fare_text,charging_rate_text,service_time,updated_at\n");
            for l in filter_lots(&ds, &q) {
                let f = |v: Option<i64>| v.map(|n| n.to_string()).unwrap_or_default();
                out.push_str(&[
                    csv_escape(&l.id), csv_escape(&l.kind), csv_escape(&l.name_zh),
                    csv_escape(&l.district_zh), csv_escape(&l.address_zh),
                    l.lat.to_string(), l.lon.to_string(),
                    f(l.total_car), f(l.available_car), f(l.charging_spaces),
                    f(l.ev_available), f(l.ev_total),
                    csv_escape(&l.fare_text), csv_escape(&l.charging_rate_text),
                    csv_escape(&l.service_time), csv_escape(&l.updated_at),
                ].join(","));
                out.push('\n');
            }
            ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], out).into_response()
        }
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

// ---------- idle exit + socket activation ----------


// ---- Batch B flagship rollout: local AI gate + evidence + PMTiles info ----
fn ai_gate_b() -> &'static std::sync::atomic::AtomicBool {
    static GATE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    GATE.get_or_init(|| std::sync::atomic::AtomicBool::new(
        std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true)))
}
fn ai_enabled_b() -> bool { ai_gate_b().load(std::sync::atomic::Ordering::Relaxed) }
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(true, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(false, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(false, "127.0.0.1:11434"))
}
async fn ai_task_h(axum::Json(req): axum::Json<serde_json::Value>) -> axum::Json<serde_json::Value> {
    let enabled = ai_enabled_b();
    axum::Json(tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "parking availability and EV charging", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| serde_json::json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"})))
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    axum::Json(serde_json::json!({
        "service": "taiwan-parking-ev",
        "evidence_status": "partial",
        "provenance_zh": "資料來源清單見 README.md 與 docs/API.md；本服務未儲存逐筆來源紀錄，未記錄者為 cannot_judge，不代表安全/正常/合格",
        "provenance_en": "Sources are listed in README.md and docs/API.md; per-record provenance is not stored by this service and unrecorded provenance is cannot_judge, never safe",
        "per_record_provenance": "cannot_judge",
        "ai_status_endpoint": "/api/ai/status",
        "generated_at_unix": now
    }))
}

async fn pmtiles_info_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "service": "taiwan-parking-ev", "status": "cannot_judge", "judgeable": false,
        "format": "PMTiles v3 (MVT, uncompressed)",
        "reason_zh": "PMTiles v3 writer 已納入 src/pmtiles.rs（含單元測試），但本批尚未將本服務 collection 接上封存產生；回 cannot_judge，絕不回空檔或臆測幾何",
        "reason_en": "PMTiles v3 writer is included (src/pmtiles.rs, unit-tested) but no collection of this service is wired to archive generation in this batch; cannot_judge, never an empty or guessed archive",
        "existing_geo_endpoints": ["/api/export/lots.geojson"],
        "max_zoom_range": [0, 14],
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "i18n_note": "Homepage main copy only in six languages; untranslated content remains zh-TW/en (partial, labelled in UI)"
    }))
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8926);
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
        tokens: Arc::new(Mutex::new(HashMap::new())),
        geocode_cache: Arc::new(Mutex::new(HashMap::new())),
        push_subscriptions: Arc::new(Mutex::new(load_push_subscriptions())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/ai/status", axum::routing::get(ai_status_h))
        .route("/api/ai/start", axum::routing::post(ai_start_h))
        .route("/api/ai/stop", axum::routing::post(ai_stop_h))
        .route("/api/ai/task", axum::routing::post(ai_task_h))
        .route("/api/evidence", axum::routing::get(evidence_h))
        .route("/api/pmtiles", axum::routing::get(pmtiles_info_h))
        .route("/manifest.webmanifest", get(manifest_asset))
        .route("/sw.js", get(service_worker_asset))
        .route("/offline.html", get(offline_asset))
        .route("/pwa.js", get(pwa_js_asset))
        .route("/icons/icon-192.png", get(|| async { png_asset(ICON_192) }))
        .route("/icons/icon-512.png", get(|| async { png_asset(ICON_512) }))
        .route("/icons/maskable-512.png", get(|| async { png_asset(ICON_MASKABLE_512) }))
        .route("/icons/apple-touch-icon.png", get(|| async { png_asset(APPLE_TOUCH_ICON) }))
        .route("/api/push/config", get(push_config_api))
        .route("/api/push/subscribe", post(push_subscribe_api))
        .route("/api/push/unsubscribe", post(push_unsubscribe_api))
        .route("/api/health", get(health))
        .route("/api/cities", get(cities_api))
        .route("/api/sources", get(sources_api))
        .route("/api/directory", get(directory_api))
        .route("/api/summary", get(summary_api))
        .route("/api/lots", get(lots_api))
        .route("/api/lot", get(lot_api))
        .route("/api/ev", get(lots_api))
        .route("/api/nearby", get(nearby_api))
        .route("/api/geocode", get(geocode_api))
        .route("/api/nearby-address", get(nearby_address_api))
        .route("/api/fee-estimate", get(fee_estimate_api))
        .route("/api/tdx/check", post(tdx_check_api))
        .route("/api/export/lots.geojson", get(export_geojson))
        .route("/api/export/lots.csv", get(export_csv))
        .with_state(app_state);
    let addr = service_core::resolve_bind(std::env::var("BIND_ADDR").ok().as_deref(), None, port);
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    println!("taiwan-parking-ev listening on http://{addr}");
    let activity = std::sync::Arc::new(service_core::Activity::new());
    let idle_secs = service_core::idle_secs_from_env();
    let app = service_core::runtime::with_activity_tracking(app, activity.clone());
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(service_core::runtime::shutdown_signal(activity, idle_secs))
        .await { eprintln!("error: server failed: {e }"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_has_22_counties() {
        assert_eq!(COUNTIES.len(), 22);
        assert_eq!(COUNTIES.iter().filter(|c| c.access.contains(&"keyless_realtime")).count(), 3);
    }

    #[test]
    fn taipei_xml_parse_and_no_data() {
        let desc = "<DATA><PARK><ID>TPE0001</ID><AREA>中山區</AREA><NAME>測試場</NAME><ADDRESS>長春路17號</ADDRESS><PAYEX>計時：100元/時</PAYEX><SERVICETIME>00:00:00-23:59:59</SERVICETIME><TW97X>302864.78</TW97X><TW97Y>2771988.96</TW97Y><TOTALCAR>17</TOTALCAR><TOTALMOTOR>0</TOTALMOTOR><ChargingStation>2</ChargingStation><EntranceCoord><EntrancecoordInfo><Xcod>25.0552</Xcod><Ycod>121.5242</Ycod></EntrancecoordInfo></EntranceCoord></PARK></DATA>";
        let avail = "<DATA><UPDATETIME>Sat Dec 26 06:35:00 CST 2026</UPDATETIME><PARK><ID>TPE0001</ID><AVAILABLECAR>-9</AVAILABLECAR><AVAILABLEMOTOR>3</AVAILABLEMOTOR></PARK></DATA>";
        let (lots, upd) = parse_taipei(desc, avail);
        assert_eq!(lots.len(), 1);
        assert_eq!(lots[0].available_car, None); // -9 = no data, not full
        assert_eq!(lots[0].available_motor, Some(3));
        assert_eq!(lots[0].charging_spaces, Some(2));
        assert_eq!(lots[0].ev_available, None);
        assert!(upd.contains("2026"));
    }

    #[test]
    fn taoyuan_xml_parse_swapped_axes() {
        let xml = "<parkingLots updatetime=\"2026-12-26 06:47:57\"><parkingLot><wgsY>121.298500</wgsY><wgsX>24.959000</wgsX><address>廣福路42號</address><parkName>大湳公有停車場</parkName><areaName>八德區</areaName><totalSpace>165</totalSpace><chargingSpaces>4</chargingSpaces><payGuide>小型車-臨停:40/時</payGuide><introduction>公有</introduction><parkId>P-BD-001</parkId><surplusSpace>85</surplusSpace></parkingLot></parkingLots>";
        let (lots, _) = parse_taoyuan(xml);
        assert_eq!(lots.len(), 1);
        assert!((lots[0].lat - 24.959).abs() < 0.001);
        assert!((lots[0].lon - 121.2985).abs() < 0.001);
        assert_eq!(lots[0].available_car, Some(85));
        assert_eq!(parse_hourly_rate(&lots[0].fare_text), Some(40.0));
    }

    #[test]
    fn twd97_conversion_taipei101_area() {
        // TWD97 point near Taipei 101 (25.033, 121.565) approx x=306800, y=2769550
        let (lat, lon) = twd97_to_wgs84(306800.0, 2769550.0);
        assert!((lat - 25.033).abs() < 0.01, "lat={lat}");
        assert!((lon - 121.565).abs() < 0.01, "lon={lon}");
    }

    #[test]
    fn hourly_rate_parsing_honest() {
        assert_eq!(parse_hourly_rate("計時：100元/時，月租10,000元/月"), Some(100.0));
        assert_eq!(parse_hourly_rate("小型車免費;"), None);
        assert_eq!(parse_hourly_rate("月租：全天10,000元/月"), None);
        assert_eq!(parse_hourly_rate("每小時50元"), Some(50.0));
        assert_eq!(parse_hourly_rate("小型車計時20元;小型車月租3500元;"), Some(20.0));
    }

    #[test]
    fn tdx_ev_live_merge() {
        let stations = json!({"UpdateTime":"2026-12-26T04:04:04+08:00","Stations":[
            {"StationID":"S1","StationName":{"Zh_tw":"測試充電站"},"PositionLat":25.03,"PositionLon":121.56,
             "ChargingPoints":3,"Connectors":[{"Type":5,"Quantity":2},{"Type":2,"Quantity":1}],
             "ChargingRate":"AC/計度/一般/ 7.8元每度","ParkingRate":"40元/時","ServiceTime":"每日/00:00-24:00"}]});
        let live = json!({"LiveStatuses":[
            {"StationID":"S1","ConnectorStatus":1},
            {"StationID":"S1","ConnectorStatus":2},
            {"StationID":"S1","ConnectorStatus":1}]});
        let lots = parse_tdx_ev(&stations, &live);
        assert_eq!(lots.len(), 1);
        assert_eq!(lots[0].ev_available, Some(2));
        assert_eq!(lots[0].ev_total, Some(3));
        assert!(lots[0].charging_rate_text.contains("J1772"));
    }

    #[test]
    fn pwa_manifest_bilingual_icons() {
        let v: Value = serde_json::from_str(MANIFEST).unwrap();
        assert!(v["name"].as_str().unwrap().contains("Taiwan Parking"));
        assert!(v["name"].as_str().unwrap().contains("台灣停車"));
        assert_eq!(v["display"], "standalone");
        assert_eq!(v["start_url"], "/");
        let icons = v["icons"].as_array().unwrap();
        assert!(icons.iter().any(|i| i["sizes"] == "192x192"));
        assert!(icons.iter().any(|i| i["sizes"] == "512x512" && i["purpose"] == "maskable"));
        // PNG magic bytes for the embedded icons.
        for bytes in [ICON_192, ICON_512, ICON_MASKABLE_512, APPLE_TOUCH_ICON] {
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        }
    }

    #[test]
    fn pwa_service_worker_and_offline() {
        assert!(SERVICE_WORKER.contains("staleWhileRevalidate"));
        assert!(SERVICE_WORKER.contains("/offline.html"));
        assert!(SERVICE_WORKER.contains("cannot_judge"));
        assert!(SERVICE_WORKER.contains("addEventListener(\"push\""));
        assert!(SERVICE_WORKER.contains("notificationclick"));
        // TDX-key requests must never be cached.
        assert!(SERVICE_WORKER.contains("X-Tdx-Client-Id"));
        assert!(OFFLINE_PAGE.contains("目前離線"));
        assert!(OFFLINE_PAGE.contains("You are offline"));
        assert!(PWA_JS.contains("beforeinstallprompt"));
        assert!(PWA_JS.contains("cannot_judge"));
    }

    #[test]
    fn vapid_key_validation_honest() {
        assert!(!valid_vapid_public_key(""));
        assert!(!valid_vapid_public_key("not-a-key"));
        assert!(!valid_vapid_public_key("AAAA")); // decodes, but not a P-256 point
        // 65-byte uncompressed point 0x04 || 64 bytes, base64url-encoded.
        let mut raw = vec![0x04u8];
        raw.extend_from_slice(&[7u8; 64]);
        let encoded = {
            const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let mut out = String::new();
            for chunk in raw.chunks(3) {
                let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
                out.push(ALPHABET[(b[0] >> 2) as usize] as char);
                out.push(ALPHABET[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
                if chunk.len() > 1 { out.push(ALPHABET[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char); }
                if chunk.len() > 2 { out.push(ALPHABET[(b[2] & 63) as usize] as char); }
            }
            out
        };
        assert!(valid_vapid_public_key(&encoded));
    }

    #[test]
    fn push_subscription_validation() {
        let good = json!({"endpoint": "https://push.example.com/sub/abc",
            "keys": {"p256dh": "BExampleKey_123", "auth": "authSecret_456"}});
        assert_eq!(validate_subscription(&good).unwrap(), "https://push.example.com/sub/abc");
        assert!(validate_subscription(&json!({"endpoint": "http://evil.example/x",
            "keys": {"p256dh": "AAAA", "auth": "BBBB"}})).is_err());
        assert!(validate_subscription(&json!({"endpoint": "https://push.example.com/x"})).is_err());
        assert!(validate_subscription(&json!({"endpoint": "https://push.example.com/x",
            "keys": {"p256dh": "", "auth": "BBBB"}})).is_err());
    }

    #[test]
    fn haversine_sanity() {
        let d = haversine_m(25.033, 121.565, 25.0478, 121.5170);
        assert!(d > 4000.0 && d < 6000.0, "d={d}");
    }
}
