# Taiwan Parking & EV Charging — Find a space and a charger

> **Pain point:** Drivers circle blocks hunting parking and chargers. This GIS shows live parking availability and EV charging, keyless for Taipei/New Taipei/Taoyuan.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-parking-ev && cd taiwan-parking-ev && cargo run --release → http://127.0.0.1:8926`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣停車與電動車充電平台（taiwan-parking-ev）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-parking-ev)](https://github.com/thorughbred78ai-svg/taiwan-parking-ev/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-1e8449)](https://github.com/thorughbred78ai-svg/taiwan-parking-ev)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-parking-ev.git && cd taiwan-parking-ev && cargo run --release`，然後開啟 <http://127.0.0.1:8926>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-parking-ev/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。無 header logo、無內建金鑰、無個人資料。

> **非官方發布。** 即時空位與充電槍狀態以營運單位即時資料與現場為準；「無即時資料」不等於已滿。費用估算僅解析費率文字中明確的每小時費率，不含月租、優惠、累進／上限與充電電費差異，實際以營運單位公告為準。程式／AI 輸出須經專業判斷，不得作為行政處分之唯一依據。

Rust axum 單一服務（綁 `127.0.0.1:8926`、前端內嵌、mimalloc、systemd socket activation＋600 秒閒置退出），提供停車即時空位＋電動車充電樁 GIS 圖台（場站位置、汽車／機車即時空位、總格、充電格位、充電槍可用數、費率與充電費率原文、服務時間）、場名／地址搜尋、地址或地標查詢鄰近場站（含距離與步行估算、地圖點選、瀏覽器定位）、費用估算器，以及 22 縣市目錄。免金鑰即時串接臺北、新北、桃園開放資料；其餘縣市經交通部 TDX 停車＋充電 API（使用者自填金鑰、不儲存）；無法串接者誠實標示並附官方連結。

## 資料來源（2026-12-26 實測）

| 來源 | 上游 | 金鑰／登入 | 實測結果 | 本服務 API |
|---|---|---|---|---|
| 臺北市停車場資訊（停管處） | `tcgbusfs.blob.core.windows.net/blobtcmsv/TCMSV_alldesc.xml`＋`TCMSV_allavailable.xml` | 免 | 200：靜態 1,791 場、即時 1,174 場（101 場 `availablecar=-9` 無資料）、688 場有充電格位；XML 版更新時間為當日。**同名 JSON 版實測停滯於 2026-10-19，故用 XML 版**；XML 無充電槍即時狀態，充電可用數標示無資料、不假造 | `city=TaipeiOpen`（預設） |
| 新北市路外公共停車場資訊＋公有路外停車場即時賸餘車位數 | `data.ntpc.gov.tw/api/datasets/B1464EF0-.../json`＋`E09B35A5-.../json`（分頁） | 免 | 200：各 1,333 筆，其中即時 921 筆為 `-9` 無資料（僅約 412 場有即時空位，如實標示）；座標 TWD97 轉 WGS84；**無充電欄位**，充電格位標示無資料 | `city=NewTaipeiOpen` |
| 桃園路外停車資訊 | `opendata.tycg.gov.tw/api/dataset/f4cc0b12-.../resource/0daad6e6-.../download`（XML） | 免 | 200：252 場，含總格／即時剩位／`chargingSpaces`（實測當日全為 0，如實顯示）／`payGuide` 費率與座標（`wgsX`=緯度、`wgsY`=經度） | `city=TaoyuanOpen` |
| 交通部 TDX 停車資訊 v1＋綠色運輸充電樁 v1 | `tdx.transportdata.tw/api/basic/v1/Parking/OffStreet/...`、`.../v1/EV/...` | 使用者自填 Client Id/Secret；訪客配額極低 | 2026-12-26 訪客模式實測可回 CarPark／ParkingAvailability／EV Station／ConnectorLiveStatus 樣本列，隨後 HTTP 429 配額用盡，本平台如實顯示不假造；金鑰路徑涵蓋 22 縣市（涵蓋以各縣市上傳 TDX 之場站為準） | `city=Taipei`…`LienchiangCounty` |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | 免 | 地標／場名可定位（如台北101）；門牌地址常查無結果 | `GET /api/geocode`、`GET /api/nearby-address` |

未公開文件化的業者／App 私有 API 本平台**不串接**；只用官方開放資料與 TDX。TDX 金鑰處理：使用者在頁面自填（只保存在頁面記憶體），經本機服務以 OAuth client_credentials 換 token（token 只快取於記憶體），不儲存、不記錄、不傳往 TDX 以外任何地方；亦可改用環境變數 `TDX_CLIENT_ID`／`TDX_CLIENT_SECRET`。申請金鑰：<https://tdx.transportdata.tw/>。即時資料快取 60 秒；上游失敗保留舊資料並標 `stale`／`error`，不把失敗講成無空位。`-9`／缺值一律「無即時資料」，不當成 0 位或已滿。

## 功能

- **GIS 圖台**：OSM／國土測繪中心底圖切換；停車場依空位狀態著色（綠／橘／紅／灰），充電站紫色，點場站看空位、充電、費率與更新時間；點地圖查附近場站。
- **即時查詢**：場名／地址關鍵字（台／臺正規化）、只看有空位、只看有充電；每 60 秒自動更新可選；GeoJSON／CSV 匯出。
- **地址查鄰近**：輸入地址、地標或場名（或瀏覽器定位／地圖點選）＋半徑，列鄰近停車場／充電站距離、步行估算（直線距離×1.2÷80m/min）與即時空位／充電可用數。
- **費用資訊與估算**：各場費率、充電費率、服務時間原文；費用估算器以費率文字中明確的每小時費率×時數（可加充電度數×自填每度電價），無明確時費率時不估算並如實說明。
- **22 縣市目錄**：逐一標示免金鑰即時／需 TDX 金鑰／官方網站與官方連結；TDX 涵蓋以各縣市上傳場站為準，未上傳者不在內，不假造。
- **雙語介面**：繁體中文／English。
- **PWA 離線＋推播框架**：`manifest.webmanifest`（雙語名稱、原創 P＋閃電圖示）可安裝為 App；Service Worker 快取 app shell，`GET /api/*` 採 stale-while-revalidate（帶 TDX 金鑰標頭的請求不快取），離線顯示橫幅提示與 `/offline.html`，即時狀態無法判讀、不假造。Web Push 訂閱框架：伺服器環境變數 `VAPID_PUBLIC_KEY`（base64url 未壓縮 P-256 公鑰）未設定或無效時，介面與 API 誠實標示 `cannot_judge`／未啟用，絕不假造推播成功；訂閱經 `POST /api/push/subscribe` 儲存（預設記憶體，設 `PUSH_SUBSCRIPTIONS_FILE=/path/file.json` 則以 600 權限存檔、勿入 repo），但**伺服器尚未外送推播**（`delivered:false`）。 金鑰產生與寄送端現況見 [docs/VAPID.md](docs/VAPID.md)。

## 限制

- 免金鑰即時僅臺北、新北、桃園三市開放資料；新北多數場站上游即時值為 `-9`（無資料），桃園僅含與市府連線之場站，臺北 XML 無充電槍即時狀態。其餘 19 縣市在本平台需使用者自填 TDX 金鑰（訪客配額極低，僅供試看），或用目錄中的官方網站。
- 路邊停車格即時空位不在上述路外停車場資料內；充電站涵蓋以 TDX 上傳之公共充電站為準，私人／未上傳充電樁不在內。
- TDX 充電槍狀態代碼以交通部標準判讀（`ConnectorStatus=1` 為可用）；若上游業者填報不一致，以現場為準。
- 門牌地址定位受 OpenStreetMap 資料完整度限制；查無時請用地標、場名或地圖點選。
- 費率由各場站營運單位決定，可能調整；估算不含月租、優惠、累進／上限、充電尖離峰與停車＋充電合併計費差異。
- 本平台為本機服務（127.0.0.1），未含帳號與雲端同步；不提供預約、付款或會員登入功能。
- PWA 離線資料為快取的舊資料，可能已過時；推播目前僅訂閱儲存框架，未設定 `VAPID_PUBLIC_KEY` 時未啟用，設定後亦尚未外送通知。Service Worker 需安全內容（`127.0.0.1`／`localhost`／HTTPS）。

## Telegram Bot 範例

[telegram/](telegram/) 附 Python 標準函式庫（零相依）Telegram Bot 範例：以指令查詢本機 API（`/lots`、`/nearby`、`/address`、`/ev`、`/fee`、`/directory` 等），並支援訂閱某場空位低於門檻時推播（`/subscribe`、`/subscriptions`、`/unsubscribe`）。Token 只經環境變數 `TELEGRAM_BOT_TOKEN` 注入、不入 repo，並以 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單限制；附免 token 的 mock／dry-run 測試。詳見 [telegram/README.md](telegram/README.md)。

## 開發

```bash
cargo test            # 單元測試（目錄、臺北/桃園解析、TWD97、費率、TDX 充電合併、距離）
cargo build --release
PORT=8926 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-parking-ev
# systemd socket activation 範例見 systemd/
```

文件：[docs/API.md](docs/API.md)、[SKILL.md](SKILL.md)、[mcp/README.md](mcp/README.md)、[examples/](examples/)、[telegram/README.md](telegram/README.md)。

## 涵蓋範圍表（22 縣市，2026-12-26 實測）

| 縣市 | 本平台 | 官方連結 |
|---|---|---|
| 臺北市 | 免金鑰即時（`TaipeiOpen`，靜態 1,791／即時 1,174 場，688 場有充電格位） | [停管處](https://pma.gov.taipei/) |
| 新北市 | 免金鑰即時（`NewTaipeiOpen`，1,333 場，410 場有即時值，無充電欄位） | [交通局](https://www.traffic.ntpc.gov.tw/) |
| 桃園 | 免金鑰即時（`TaoyuanOpen`，252 場） | [停車資訊系統](https://epark.tycg.gov.tw/) |
| 臺中市、臺南市、高雄市、基隆市、新竹市、新竹縣、苗栗縣、彰化縣、南投縣、雲林縣、嘉義縣、嘉義市、屏東縣、宜蘭縣、花蓮縣、臺東縣、澎湖縣、金門縣、連江縣 | 需 TDX 金鑰（停車＋充電，涵蓋以各縣市上傳 TDX 為準） | 見 `/api/directory` 逐縣市官方連結 |

---

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-parking-ev)](https://github.com/thorughbred78ai-svg/taiwan-parking-ev/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-1e8449)](https://github.com/thorughbred78ai-svg/taiwan-parking-ev)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-parking-ev.git && cd taiwan-parking-ev && cargo run --release`, then open <http://127.0.0.1:8926>. Prebuilt binary (Linux x86_64) in [Releases](https://github.com/thorughbred78ai-svg/taiwan-parking-ev/releases).

Creator: HHHuang. License: MIT OR Apache-2.0 (see LICENSE). No header logo, no built-in keys, no personal data.

> **Unofficial.** Realtime spaces and connector status follow operator data and on-site conditions; "no realtime data" does not mean full. Fee estimates only parse an explicit hourly rate from fare text and exclude monthly passes, discounts, progressive/capped pricing and charging price differences. Program/AI output requires professional judgment and must not be the sole basis for administrative action.

A single Rust axum service (binds `127.0.0.1:8926`, embedded frontend, mimalloc, systemd socket activation + 600s idle exit) providing a GIS map of realtime parking spaces and EV chargers (locations, car/motorcycle spaces, totals, charging spaces, available connectors, fare and charging-rate text, service hours), name/address search, nearby-by-address/landmark (distance and walk estimate, map click, browser geolocation), a fee estimator, and a 22-county directory. Keyless realtime from Taipei, New Taipei and Taoyuan open data; other counties via MOTC TDX parking+EV APIs with a user-supplied key (never stored); anything that cannot be integrated is honestly labelled with official links.

## Data sources (verified 2026-12-26)

| Source | Upstream | Key | Verified result | API here |
|---|---|---|---|---|
| Taipei parking (Parking Management Office) | `TCMSV_alldesc.xml` + `TCMSV_allavailable.xml` | none | 200: 1,791 static lots, 1,174 realtime lots (101 with `-9` no-data), 688 lots with charging spaces; XML timestamps current. **The JSON variant was frozen at 2026-10-19, so XML is used**; XML has no live connector status, shown as no-data | `city=TaipeiOpen` (default) |
| New Taipei off-street parking + realtime spaces | `data.ntpc.gov.tw/api/datasets/B1464EF0-...` + `E09B35A5-...` (paged) | none | 200: 1,333 + 1,333 rows, 921 realtime rows are `-9` no-data (only 410 lots have live values, honestly labelled); TWD97 converted to WGS84; **no charging field** | `city=NewTaipeiOpen` |
| Taoyuan off-street parking | `opendata.tycg.gov.tw/.../download` (XML) | none | 200: 252 lots with total/surplus/`chargingSpaces` (all zero on the verified day, shown as-is)/`payGuide` and coordinates (`wgsX`=lat, `wgsY`=lon) | `city=TaoyuanOpen` |
| MOTC TDX Parking v1 + EV charging v1 | `tdx.transportdata.tw/api/basic/v1/Parking/OffStreet/...`, `.../v1/EV/...` | user-supplied Client Id/Secret; tiny guest quota | On 2026-12-26 guest mode returned sample CarPark/ParkingAvailability/EV Station/ConnectorLiveStatus rows, then HTTP 429; shown honestly. Key path covers 22 counties (limited to lots/stations each county uploads to TDX) | `city=Taipei`...`LienchiangCounty` |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | none | Landmarks/lot names geocode; house numbers often not found | `GET /api/geocode`, `GET /api/nearby-address` |

Undocumented operator/app private APIs are **not** integrated; only official open data and TDX. TDX keys entered in the page live only in page memory, are exchanged via the local service for a token cached in memory only, and are never stored, logged, or sent anywhere except TDX; env vars `TDX_CLIENT_ID`/`TDX_CLIENT_SECRET` also work. Apply at <https://tdx.transportdata.tw/>. Realtime data is cached 60s; on upstream failure stale data is kept and labelled `stale`/`error`. `-9`/missing always means "no realtime data", never zero or full.

## Features

- **GIS map**: OSM/NLSC basemaps; lots coloured by space status (green/orange/red/grey), EV stations purple; click a lot for spaces, charging, fares and update time; click the map for nearby lots.
- **Realtime search**: name/address keywords, only-with-spaces, only-with-charging filters; optional 60s auto-refresh; GeoJSON/CSV export.
- **Nearby by address**: address, landmark or lot name (or geolocation/map click) + radius, with distance, walk estimate (straight-line x1.2 / 80m/min) and live spaces/connectors.
- **Fares and estimator**: original fare, charging-rate and service-hour text; estimator multiplies an explicit hourly rate by hours (plus optional kWh x your price per kWh), and declines to estimate when no clear hourly rate exists.
- **22-county directory**: keyless realtime / TDX key / official site per county with official links; TDX coverage is limited to uploaded lots/stations and is never fabricated.
- **Bilingual UI**: Traditional Chinese / English.
- **PWA offline + push framework**: installable via `manifest.webmanifest` (bilingual names, original P + bolt icons); the service worker caches the app shell and serves `GET /api/*` stale-while-revalidate (requests carrying TDX key headers are never cached), with an offline banner and `/offline.html`; realtime status cannot be judged offline and is never fabricated. Web Push subscription framework: without a valid `VAPID_PUBLIC_KEY` env var (base64url uncompressed P-256 public key) the UI and API honestly report `cannot_judge` / not enabled and never fake delivery; subscriptions are stored via `POST /api/push/subscribe` (memory by default, or mode-600 file via `PUSH_SUBSCRIPTIONS_FILE=/path/file.json`, never commit it), but **the server does not send pushes yet** (`delivered:false`). Key generation and honest sender status: [docs/VAPID.md](docs/VAPID.md).

## Limitations

- Keyless realtime covers only Taipei, New Taipei and Taoyuan open data; most New Taipei lots report `-9` upstream, Taoyuan includes only city-connected lots, and Taipei XML has no live connector status. The other 19 counties need a user-supplied TDX key here (guest quota is tiny, for preview only) or the official sites in the directory.
- On-street metered spaces are not in these off-street datasets; EV coverage is limited to public stations uploaded to TDX.
- TDX connector status is interpreted per the MOTC standard (`ConnectorStatus=1` = available); on-site conditions prevail if operator reporting differs.
- House-number geocoding is limited by OpenStreetMap completeness; use landmarks, lot names or map clicks when not found.
- Fares are set by operators and may change; estimates exclude monthly passes, discounts, progressive/capped pricing, peak/off-peak charging and combined parking+charging billing differences.
- Local service only (127.0.0.1), no accounts or cloud sync; no reservation, payment or membership login.
- PWA offline data is cached and may be stale; push is a subscription-storage framework only — not enabled without `VAPID_PUBLIC_KEY`, and no notifications are sent yet even when configured. Service workers need a secure context (`127.0.0.1`/`localhost`/HTTPS).

## Telegram bot example

[telegram/](telegram/) contains a zero-dependency Python Telegram bot example querying the local API (`/lots`, `/nearby`, `/address`, `/ev`, `/fee`, `/directory`, etc.) with low-space subscriptions (`/subscribe`, `/subscriptions`, `/unsubscribe`). The token is injected only via `TELEGRAM_BOT_TOKEN`, never committed, with a `TELEGRAM_ALLOWED_CHAT_IDS` whitelist; includes token-free mock/dry-run tests. See [telegram/README.md](telegram/README.md).

## Development

```bash
cargo test
cargo build --release
PORT=8926 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-parking-ev
# systemd socket activation example in systemd/
```

Docs: [docs/API.md](docs/API.md), [SKILL.md](SKILL.md), [mcp/README.md](mcp/README.md), [examples/](examples/), [telegram/README.md](telegram/README.md).

## Coverage (22 counties, verified 2026-12-26)

| County | Here | Official |
|---|---|---|
| Taipei | Keyless realtime (`TaipeiOpen`, 1,791 static / 1,174 realtime lots, 688 with charging) | [Parking office](https://pma.gov.taipei/) |
| New Taipei | Keyless realtime (`NewTaipeiOpen`, 1,333 lots, ~412 with live values, no charging field) | [Transportation Dept.](https://www.traffic.ntpc.gov.tw/) |
| Taoyuan | Keyless realtime (`TaoyuanOpen`, 252 lots) | [Parking system](https://epark.tycg.gov.tw/) |
| Taichung, Tainan, Kaohsiung, Keelung, Hsinchu City/County, Miaoli, Changhua, Nantou, Yunlin, Chiayi County/City, Pingtung, Yilan, Hualien, Taitung, Penghu, Kinmen, Lienchiang | TDX key required (parking+EV, coverage = county uploads to TDX) | Per-county official links in `/api/directory` |

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
