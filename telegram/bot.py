#!/usr/bin/env python3
"""Telegram bot example for taiwan-parking-ev (zero dependencies, stdlib only).

Token ONLY via env TELEGRAM_BOT_TOKEN (never commit it).
Whitelist via TELEGRAM_ALLOWED_CHAT_IDS (comma-separated).
Local API base via PARKING_API_BASE (default http://127.0.0.1:8926).
TDX keys, if needed, via env TDX_CLIENT_ID / TDX_CLIENT_SECRET (sent as
headers to the local service only; the service never stores them).

Commands:
  /start /help
  /lots [city] [keyword]        search lots (default TaipeiOpen)
  /ev [city] [keyword]          lots/stations with charging
  /nearby <lat> <lon> [city]    nearby lots
  /address <query> [city]       nearby by address/landmark
  /fee <city> <id> <hours>      fee estimate
  /directory                    22-county directory summary
  /subscribe <city> <id> <min>  alert when available_car drops below min
  /subscriptions /unsubscribe <city> <id>
"""
import json
import os
import sys
import time
import urllib.parse
import urllib.request

API_BASE = os.environ.get("PARKING_API_BASE", "http://127.0.0.1:8926").rstrip("/")
SUBS_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "subscriptions.json")


def api_get(path, params=None):
    url = API_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    headers = {"Accept": "application/json"}
    tid, tsec = os.environ.get("TDX_CLIENT_ID", ""), os.environ.get("TDX_CLIENT_SECRET", "")
    if tid and tsec:
        headers["X-Tdx-Client-Id"] = tid
        headers["X-Tdx-Client-Secret"] = tsec
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read().decode("utf-8"))


def fmt_lot(l):
    if l.get("kind") == "ev":
        avail = l.get("ev_available")
        status = "無即時資料" if avail is None else f"可用充電槍 {avail}/{l.get('ev_total') or '—'}"
    else:
        avail = l.get("available_car")
        status = "無即時資料" if avail is None else (f"空位 {avail}" if avail > 0 else "已滿 0")
        if l.get("charging_spaces"):
            status += f"，充電格位 {l['charging_spaces']}"
    dist = f"，{int(l['distance_m'])}m" if l.get("distance_m") is not None else ""
    fare = f"\n  費率：{l['fare_text']}" if l.get("fare_text") else ""
    return f"• {l.get('name_zh','')}（{status}{dist}）\n  {l.get('district_zh','')} {l.get('address_zh','')}{fare}"


def fmt_lots(v, title):
    lots = v.get("lots", [])[:10]
    meta = v.get("meta", {})
    head = f"{title}（{meta.get('source_zh','')}，共 {meta.get('count','?')} 場"
    if meta.get("upstream_updated_at"):
        head += f"，更新 {meta['upstream_updated_at']}"
    head += "）"
    if not lots:
        return head + "\n查無符合場站（無即時資料不等於已滿）。"
    return head + "\n" + "\n".join(fmt_lot(l) for l in lots)


def load_subs():
    try:
        with open(SUBS_PATH, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return []


def save_subs(subs):
    with open(SUBS_PATH, "w", encoding="utf-8") as f:
        json.dump(subs, f, ensure_ascii=False, indent=1)


def handle_command(text, chat_id):
    parts = text.strip().split()
    if not parts:
        return None
    cmd, args = parts[0].split("@")[0].lower(), parts[1:]
    try:
        if cmd in ("/start", "/help"):
            return ("台灣停車與充電查詢（非官方）\n"
                    "/lots [city] [關鍵字] 查停車場\n/ev [city] [關鍵字] 查充電\n"
                    "/nearby <lat> <lon> [city]\n/address <地址/地標> [city]\n"
                    "/fee <city> <id> <小時>\n/directory 22縣市目錄\n"
                    "/subscribe <city> <id> <門檻> 空位低於門檻推播\n"
                    "city 預設 TaipeiOpen（免金鑰）；NewTaipeiOpen、TaoyuanOpen 亦免金鑰，其餘需 TDX 金鑰。")
        if cmd in ("/lots", "/ev"):
            city = args[0] if args and args[0][0].isalpha() and "Open" in args[0] or (args and args[0] in
                   ("Taipei","NewTaipei","Taoyuan","Taichung","Tainan","Kaohsiung")) else "TaipeiOpen"
            kw = " ".join(args[1:] if city != "TaipeiOpen" or (args and args[0] == "TaipeiOpen") else args)
            params = {"city": city, "q": kw, "limit": 10}
            if cmd == "/ev":
                params["only_ev"] = "1"
            return fmt_lots(api_get("/api/lots", params), "充電場站" if cmd == "/ev" else "停車場")
        if cmd == "/nearby" and len(args) >= 2:
            city = args[2] if len(args) > 2 else "TaipeiOpen"
            return fmt_lots(api_get("/api/nearby", {"city": city, "lat": args[0], "lon": args[1], "radius": 1000}), "鄰近場站")
        if cmd == "/address" and args:
            city = "TaipeiOpen"
            if args[-1].endswith("Open"):
                city, args = args[-1], args[:-1]
            return fmt_lots(api_get("/api/nearby-address", {"city": city, "q": " ".join(args), "radius": 1000}), "地址鄰近場站")
        if cmd == "/fee" and len(args) >= 3:
            v = api_get("/api/fee-estimate", {"city": args[0], "id": args[1], "hours": args[2]})
            est = v.get("parking_estimate_twd")
            return (f"費率：{v.get('fare_text') or '（無）'}\n"
                    + (f"停車估算（{args[2]} 小時）：NT${est}" if est is not None
                       else "費率文字無明確每小時費率，不估算。")
                    + f"\n{v.get('note_zh','')}")
        if cmd == "/directory":
            v = api_get("/api/directory")
            lines = []
            for c in v.get("counties", []):
                access = "/".join({"keyless_realtime": "免金鑰即時", "tdx_key": "需TDX金鑰",
                                   "official_site": "官方網站"}.get(a, a) for a in c["access"])
                lines.append(f"{c['name_zh']}：{access} {c['official_url']}")
            return "22 縣市目錄\n" + "\n".join(lines)
        if cmd == "/subscribe" and len(args) >= 3:
            subs = [s for s in load_subs() if not (s["chat_id"] == chat_id and s["city"] == args[0] and s["id"] == args[1])]
            subs.append({"chat_id": chat_id, "city": args[0], "id": args[1],
                         "min_available": int(args[2]), "last_alert": 0})
            save_subs(subs)
            return f"已訂閱 {args[0]} {args[1]}：空位低於 {args[2]} 時推播。"
        if cmd == "/subscriptions":
            mine = [s for s in load_subs() if s["chat_id"] == chat_id]
            return "\n".join(f"{s['city']} {s['id']} 門檻 {s['min_available']}" for s in mine) or "無訂閱。"
        if cmd == "/unsubscribe" and len(args) >= 2:
            save_subs([s for s in load_subs()
                       if not (s["chat_id"] == chat_id and s["city"] == args[0] and s["id"] == args[1])])
            return "已取消訂閱。"
        return "未知指令，輸入 /help 看用法。"
    except Exception as e:
        return f"查詢失敗：{e}（上游失敗不等於無空位）"


def check_subscriptions(send):
    subs = load_subs()
    changed = False
    for s in subs:
        try:
            v = api_get("/api/lot", {"city": s["city"], "id": s["id"]})
            lot = v.get("lot", {})
            avail = lot.get("available_car")
            if avail is not None and avail < s["min_available"] and time.time() - s.get("last_alert", 0) > 1800:
                send(s["chat_id"], f"空位警示：{lot.get('name_zh','')} 目前空位 {avail}"
                                   f"（門檻 {s['min_available']}，{lot.get('address_zh','')}）")
                s["last_alert"] = time.time()
                changed = True
        except Exception:
            continue
    if changed:
        save_subs(subs)


def main():
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("TELEGRAM_BOT_TOKEN not set; dry-run: python3 test_bot.py", file=sys.stderr)
        return 2
    allowed = {x.strip() for x in os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "").split(",") if x.strip()}

    def tg(method, payload):
        req = urllib.request.Request(
            f"https://api.telegram.org/bot{token}/{method}",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=70) as r:
            return json.loads(r.read().decode("utf-8"))

    def send(chat_id, text):
        tg("sendMessage", {"chat_id": chat_id, "text": text[:4000]})

    offset, last_check = 0, 0.0
    print("taiwan-parking-ev telegram bot polling...")
    while True:
        try:
            updates = tg("getUpdates", {"offset": offset, "timeout": 50}).get("result", [])
            for u in updates:
                offset = u["update_id"] + 1
                msg = u.get("message") or {}
                chat_id = str((msg.get("chat") or {}).get("id", ""))
                text = msg.get("text", "")
                if not text:
                    continue
                if allowed and chat_id not in allowed:
                    continue
                reply = handle_command(text, chat_id)
                if reply:
                    send(chat_id, reply)
            if time.time() - last_check > 300:
                last_check = time.time()
                check_subscriptions(send)
        except Exception as e:
            print(f"poll error: {e}", file=sys.stderr)
            time.sleep(5)


if __name__ == "__main__":
    sys.exit(main())
