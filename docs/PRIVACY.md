# 隱私說明 / Privacy

## 繁體中文
- 本工具**不蒐集、不上傳**使用者資料，無追蹤、無分析 SDK。
- API key / token 只存本機環境變數或本機設定檔（建議權限 600），不寫入 repo、不回傳前端。
- 本機服務預設綁定 `127.0.0.1`；使用者輸入資料只存本機（若有）。
- Web Push 訂閱（endpoint 與訂閱金鑰）只儲存於本機（預設記憶體；設定 `PUSH_SUBSCRIPTIONS_FILE` 時存本機檔案、權限 600），不外送、不上傳；伺服器目前不發送推播。未設定 `VAPID_PUBLIC_KEY` 時推播未啟用（`cannot_judge`）。PWA 離線快取只存在使用者瀏覽器。
- 外部連線（依原始碼實際 endpoint 盤點）：
- `api.telegram.org`
- `data.ntpc.gov.tw`
- `epark.tycg.gov.tw`
- `img.shields.io`
- `nominatim.openstreetmap.org`
- `opendata.tycg.gov.tw`
- `parkweb.tainan.gov.tw`
- `pma.gov.taipei`
- `tcgbusfs.blob.core.windows.net`
- `tdx.transportdata.tw`
- `tile.openstreetmap.org`
- `unpkg.com`
- `wmts.nlsc.gov.tw`
- `www.chcg.gov.tw`
- `www.chiayi.gov.tw`
- 匯入檔案時請勿含個人資料；範例資料為合成/公開資料。重要決策請依主管機關與專業判斷。

## English
- This tool **does not collect or upload** user data; no tracking or analytics SDK.
- API keys/tokens stay in local environment variables or local config (mode 600 recommended), never in the repo or returned to the frontend.
- Local service binds `127.0.0.1` by default; user input is stored locally only (if at all).
- Web Push subscriptions (endpoint and subscription keys) are stored only locally (memory by default; a mode-600 local file when `PUSH_SUBSCRIPTIONS_FILE` is set), never sent out or uploaded; the server does not send pushes yet. Without `VAPID_PUBLIC_KEY`, push is not enabled (`cannot_judge`). The PWA offline cache lives only in the user's browser.
- External connections (inventoried from actual endpoints in source):
- `api.telegram.org`
- `data.ntpc.gov.tw`
- `epark.tycg.gov.tw`
- `img.shields.io`
- `nominatim.openstreetmap.org`
- `opendata.tycg.gov.tw`
- `parkweb.tainan.gov.tw`
- `pma.gov.taipei`
- `tcgbusfs.blob.core.windows.net`
- `tdx.transportdata.tw`
- `tile.openstreetmap.org`
- `unpkg.com`
- `wmts.nlsc.gov.tw`
- `www.chcg.gov.tw`
- `www.chiayi.gov.tw`
- Do not import files containing personal data; sample data is synthetic/public. Rely on competent authorities and professional judgement for important decisions.
