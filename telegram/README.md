# Telegram Bot 範例 / Telegram Bot Example

零相依 Python 標準函式庫範例，查詢本機 `taiwan-parking-ev` API。
Zero-dependency Python stdlib example querying the local API.

## 使用 / Usage

```bash
# 先啟動本機服務（另一個終端）
cargo run --release

# Token 只經環境變數注入，不要寫入 repo / Token via env only, never commit
export TELEGRAM_BOT_TOKEN="..."                 # 向 @BotFather 申請
export TELEGRAM_ALLOWED_CHAT_IDS="123456789"    # 白名單（逗號分隔），強烈建議設定
export PARKING_API_BASE="http://127.0.0.1:8926" # 選填
# 選填：TDX 金鑰（只傳給本機服務標頭，本服務不儲存）
# export TDX_CLIENT_ID="..." TDX_CLIENT_SECRET="..."
python3 telegram/bot.py
```

## 指令 / Commands

- `/lots [city] [關鍵字]` 查停車場（預設 `TaipeiOpen` 免金鑰）
- `/ev [city] [關鍵字]` 查有充電之場站
- `/nearby <lat> <lon> [city]`、`/address <地址/地標> [city]`
- `/fee <city> <id> <小時>` 費用估算
- `/directory` 22 縣市目錄
- `/subscribe <city> <id> <門檻>` 空位低於門檻推播（每 5 分鐘檢查、30 分鐘冷卻；訂閱存 `subscriptions.json`，已 gitignore）
- `/subscriptions`、`/unsubscribe <city> <id>`

「無即時資料」不等於已滿，bot 回覆會如實標示並附上游更新時間。

## 測試 / Test（免 token、免網路）

```bash
python3 telegram/test_bot.py
```
