# MCP 整合說明 / MCP Integration

本專案**不內建 MCP server**；以 HTTP API 為整合面，MCP wrapper 只需轉呼叫本機 API。
This project does **not** bundle an MCP server; wrap the local HTTP API instead.

## 建議工具 / Suggested tools

| Tool | 對應 API |
|---|---|
| `parking_directory` | `GET /api/directory` |
| `parking_summary(city)` | `GET /api/summary?city=` |
| `parking_search(city, q, only_available, only_ev)` | `GET /api/lots?...` |
| `parking_nearby(city, lat, lon, radius)` | `GET /api/nearby?...` |
| `parking_nearby_address(city, q, radius)` | `GET /api/nearby-address?...` |
| `ev_search(city, q)` | `GET /api/lots?kind=ev&...` |
| `parking_fee_estimate(city, id, hours, kwh, rate_per_kwh)` | `GET /api/fee-estimate?...` |

## 注意 / Notes

- 服務先啟動：`cargo run --release`（127.0.0.1:8926），或 systemd socket activation。
- TDX 金鑰由 wrapper 以標頭 `X-Tdx-Client-Id`/`X-Tdx-Client-Secret` 傳入（來自使用者環境變數），
  本服務不儲存、不記錄；wrapper 亦不得將金鑰寫入 repo 或 log。
- `available_car: null` 是「無即時資料」，回答時不得講成已滿或 0 位；須附上游更新時間（`meta.upstream_updated_at`）。
- 費用估算為 null 時如實說明無明確時費率，附費率原文。
