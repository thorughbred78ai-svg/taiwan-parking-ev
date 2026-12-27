---
name: taiwan-parking-ev
description: 台灣停車與電動車充電平台（Rust axum, 127.0.0.1:8926）：GIS 停車場/充電站、即時空位、充電格位與可用充電槍、費率與費用估算、地址查鄰近。免金鑰臺北/新北/桃園即時；22 縣市可經使用者自填 TDX 金鑰查詢停車+充電（不儲存）；22 縣市目錄。Use for Taiwan parking lots, realtime spaces, EV chargers, fares and nearby-by-address.
---

# 台灣停車與電動車充電平台 / Taiwan Parking & EV Charging Platform

創作者 Creator: HHHuang。授權 License: MIT。非官方，即時空位、充電狀態與費用以營運單位及現場為準；「無即時資料」不等於已滿。

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8926
# 或 systemd socket activation（systemd/ 目錄），閒置 600 秒自動退出
```

## 資料來源（2026-12-26 實測）/ Sources (verified 2026-12-26)

- `city=TaipeiOpen`（預設，免金鑰）：臺北停管處 XML，靜態 1,791 場、即時 1,174 場、688 場有充電格位；JSON 版停滯於 2026-10-19 故用 XML；XML 無充電槍即時狀態（標示無資料）。
- `city=NewTaipeiOpen`（免金鑰）：新北 1,333 場，410 場有即時值（其餘 -9 無資料）；無充電欄位。
- `city=TaoyuanOpen`（免金鑰）：桃園 252 場，含充電格位與費率。
- `city=Taipei|Taichung|...|LienchiangCounty`：交通部 TDX 停車 v1 + 充電樁 v1，使用者自填金鑰（標頭或環境變數，不儲存）；訪客配額極低，2026-12-26 實測樣本後 429。
- `GET /api/directory`：22 縣市存取方式與官方連結。
- 地址定位：場名比對＋Nominatim；門牌常查無，改用地標/場名/地圖點選。未公開文件化 API 不串接。

## 常用 API / API

- `GET /api/directory` 22 縣市目錄
- `GET /api/summary?city=TaipeiOpen` 彙總
- `GET /api/lots?city=&q=&only_available=1&only_ev=1&kind=parking|ev` 場站搜尋
- `GET /api/lot?city=&id=` 單一場站
- `GET /api/nearby?city=&lat=&lon=&radius=1000` 鄰近場站
- `GET /api/nearby-address?city=&q=台北101&radius=1000` 地址查鄰近
- `GET /api/fee-estimate?city=&id=&hours=2&kwh=20&rate_per_kwh=8` 費用估算
- `GET /api/export/lots.geojson`、`GET /api/export/lots.csv`
- PWA：`/manifest.webmanifest`、`/sw.js`（app shell 快取＋API stale-while-revalidate）、`/offline.html`；推播框架 `GET /api/push/config`、`POST /api/push/subscribe|unsubscribe`（`VAPID_PUBLIC_KEY` 未設定標 `cannot_judge` 未啟用；訂閱只儲存不外送）

完整文件見 docs/API.md；MCP 整合說明見 mcp/README.md。
