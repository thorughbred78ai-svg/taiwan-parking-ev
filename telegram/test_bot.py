#!/usr/bin/env python3
"""Mock/dry-run tests: no Telegram token, no network (API stubbed)."""
import bot

SAMPLE = {"ok": True, "meta": {"source_zh": "測試來源", "count": 2,
                               "upstream_updated_at": "2026-12-26 06:35"},
          "lots": [
              {"id": "TPE0001", "kind": "parking", "name_zh": "測試停車場", "district_zh": "中山區",
               "address_zh": "長春路17號", "available_car": 14, "charging_spaces": 2,
               "fare_text": "計時：100元/時"},
              {"id": "TPE0002", "kind": "parking", "name_zh": "無資料場", "district_zh": "信義區",
               "address_zh": "信義路5段5號", "available_car": None, "charging_spaces": 0,
               "fare_text": ""}]}

calls = []
def fake_api(path, params=None):
    calls.append((path, params))
    if path == "/api/directory":
        return {"ok": True, "counties": [
            {"name_zh": "臺北市", "access": ["keyless_realtime", "official_site"],
             "official_url": "https://pma.gov.taipei/"}]}
    if path == "/api/fee-estimate":
        return {"ok": True, "fare_text": "計時：100元/時", "parking_estimate_twd": 200,
                "note_zh": "估算說明"}
    return SAMPLE

bot.api_get = fake_api

out = bot.handle_command("/lots TaipeiOpen 測試", "1")
assert "測試停車場" in out and "空位 14" in out and "充電格位 2" in out, out
assert "無即時資料" in out and "已滿" not in out.split("無資料場")[1].split("\n")[0], out
out = bot.handle_command("/ev", "1")
assert calls[-1][1].get("only_ev") == "1", calls
out = bot.handle_command("/fee TaipeiOpen TPE0001 2", "1")
assert "NT$200" in out, out
out = bot.handle_command("/directory", "1")
assert "臺北市" in out and "免金鑰即時" in out, out
out = bot.handle_command("/help", "1")
assert "/lots" in out, out
print("telegram bot mock tests: OK")
