# API 文件 / API Documentation — taiwan-parking-ev

Base: `http://127.0.0.1:8926`。所有回應 JSON（匯出除外），`ok:false` 時含 `error`。
All responses are JSON (except exports); failures carry `ok:false` and `error`.

## 資料集代碼 / Dataset codes (`city`)

- 免金鑰 No key: `TaipeiOpen`（預設 default）、`NewTaipeiOpen`、`TaoyuanOpen`
- TDX（使用者自填金鑰，標頭 `X-Tdx-Client-Id` / `X-Tdx-Client-Secret`，或環境變數 `TDX_CLIENT_ID`/`TDX_CLIENT_SECRET`；不儲存）:
  `Taipei`, `NewTaipei`, `Taoyuan`, `Taichung`, `Tainan`, `Kaohsiung`, `Keelung`, `Hsinchu`,
  `HsinchuCounty`, `MiaoliCounty`, `ChanghuaCounty`, `NantouCounty`, `YunlinCounty`,
  `ChiayiCounty`, `Chiayi`, `PingtungCounty`, `YilanCounty`, `HualienCounty`,
  `TaitungCounty`, `PenghuCounty`, `KinmenCounty`, `LienchiangCounty`

即時值語意：`available_car: null` = 上游無即時資料（-9/缺值），不是 0 位或已滿。
`available_car: null` means no realtime data upstream, never zero/full.

## Endpoints

### `GET /api/health`
`{"ok":true,"service":"taiwan-parking-ev","version":"1.0.0","port":8926}`

### `GET /api/cities`
資料集清單（含中心座標、是否免金鑰）。

### `GET /api/sources`
資料來源、2026-12-26 實測結果與 TDX 金鑰處理說明。

### `GET /api/directory`
22 縣市目錄：`code, name_zh/en, dataset, access[]（keyless_realtime|tdx_key|official_site）,
official_name_zh/en, official_url, note_zh/en, tdx_apply_url`。

### `GET /api/summary?city=TaipeiOpen`
彙總：場站數、停車/充電數、有即時空位數、有充電數、即時空位總和、上游更新時間、`stale/error`。

### `GET /api/lots?city=&q=&kind=&only_available=1&only_ev=1&limit=2000`
場站搜尋。`kind=parking|ev`（ev 含充電站與有充電格位之停車場）。
每筆：`id, kind, name_zh/en, district_zh, address_zh, lat, lon, total_car, available_car,
total_motor, available_motor, charging_spaces, ev_available, ev_total, has_ev,
fare_text, charging_rate_text, service_time, operator_text, updated_at, hourly_rate_twd, maps_url`。

### `GET /api/lot?city=&id=`
單一場站；查無回 404。

### `GET /api/nearby?city=&lat=&lon=&radius=1000&only_available=&only_ev=&kind=`
鄰近場站（依距離排序，附 `distance_m`、`walk_minutes_est`）。

### `GET /api/geocode?city=&q=台北101`
地址/地標定位（場名比對優先，其次 Nominatim）；查無回 404 並說明改用地標/場名/地圖點選。

### `GET /api/nearby-address?city=&q=&radius=1000`
地址查鄰近場站，含 `geocode` 結果。

### `GET /api/fee-estimate?city=&id=&hours=2&kwh=20&rate_per_kwh=8`
費用估算：停車＝費率文字明確每小時費率×時數；充電＝kwh×自填每度電價。
無明確時費率時 `parking_estimate_twd: null` 並附說明，不假造。

### `POST /api/tdx/check`
Body `{"client_id":"...","client_secret":"..."}` 或標頭；驗證 TDX 金鑰（token 僅記憶體快取）。
未填金鑰回訪客模式說明與申請連結。

### `GET /api/export/lots.geojson?city=&q=&only_ev=1`
### `GET /api/export/lots.csv?city=&q=&only_available=1`
GeoJSON / CSV 匯出（篩選參數同 `/api/lots`）。

## PWA / Web Push

### `GET /manifest.webmanifest`、`GET /sw.js`、`GET /offline.html`、`GET /pwa.js`、`GET /icons/*.png`
PWA 資產（雙語名稱、原創圖示）。Service Worker 快取 app shell；`GET /api/*`
stale-while-revalidate（帶 `X-Tdx-*` 標頭不快取）；離線無快取回 503
`{"ok":false,"offline":true,"status":"cannot_judge"}`，不假造資料。

### `GET /api/push/config`
`{"ok":true,"enabled":false,"status":"cannot_judge","vapid_public_key":null,
"subscriptions_count":0,"storage":"memory","sends_pushes":false,...}`
公鑰由環境變數 `VAPID_PUBLIC_KEY` 讀取（base64url 未壓縮 P-256 公鑰，65 bytes）；
未設定／無效時 `enabled:false`、`status:"cannot_judge"`，誠實標示未啟用。

### `POST /api/push/subscribe`
Body 為瀏覽器 `PushSubscription.toJSON()`（`endpoint` 須 https、`keys.p256dh`/`keys.auth`
須 base64url）。儲存訂閱（預設記憶體；`PUSH_SUBSCRIPTIONS_FILE` 設定時以 600 存檔）
但**不外送**：回 `{"ok":true,"stored":true,"delivered":false,
"status":"stored_not_sent"|"cannot_judge",...}`，絕不假造推播成功。

### `POST /api/push/unsubscribe`
Body `{"endpoint":"..."}`；移除已儲存訂閱，回 `{"ok":true,"removed":true|false}`。
