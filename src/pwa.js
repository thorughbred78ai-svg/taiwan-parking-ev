/* taiwan-parking-ev PWA UI: install prompt, offline banner, Web Push.
 * Creator: HHHuang. License: MIT.
 * Honest states only: when the server has no VAPID_PUBLIC_KEY configured,
 * push is reported as cannot_judge / not enabled and no subscription is
 * attempted; a stored subscription is never reported as a delivered push
 * (the server stores subscriptions and does not send pushes yet). */
(function () {
  "use strict";
  var I18N = {
    zh: {
      h: "離線與推播（PWA）",
      note: "可安裝為 App；離線時顯示已快取畫面與最近一次 API 資料（stale-while-revalidate），即時狀態無法判讀、不假造。推播需伺服器設定 VAPID_PUBLIC_KEY 才啟用。",
      install: "安裝 App",
      installHint: "若未出現安裝按鈕，請用瀏覽器選單的「安裝應用程式／加到主畫面」。",
      installed: "已安裝（以 App 模式執行中）。",
      installReady: "可安裝：點「安裝 App」。",
      installDismissed: "已取消安裝；之後仍可由瀏覽器選單安裝。",
      offline: "目前離線：顯示已快取資料，即時空位／充電狀態無法判讀（不等於有空位或已滿）。",
      online: "已恢復連線，正在更新資料…",
      push: "訂閱推播",
      pushUnsub: "取消推播訂閱",
      pushChecking: "檢查推播狀態中…",
      pushUnsupported: "此瀏覽器不支援 Web Push（cannot_judge）。",
      pushNotEnabled: "推播未啟用（cannot_judge）：伺服器未設定 VAPID_PUBLIC_KEY，不會假造推播成功。",
      pushDenied: "通知權限被拒絕，未訂閱。",
      pushStored: "訂閱已儲存於伺服器；目前僅為訂閱框架，伺服器尚未外送推播（未送達任何通知）。",
      pushAlready: "已訂閱推播（訂閱儲存於伺服器；伺服器尚未外送推播）。",
      pushUnsubscribed: "已取消推播訂閱。",
      pushError: "推播操作失敗",
      swUnsupported: "此瀏覽器不支援 Service Worker，離線功能無法判讀（cannot_judge）。"
    },
    en: {
      h: "Offline & push (PWA)",
      note: "Installable as an app; offline it shows the cached shell and the last API responses (stale-while-revalidate). Realtime status cannot be judged offline and is never fabricated. Push needs VAPID_PUBLIC_KEY configured on the server.",
      install: "Install app",
      installHint: "If no install button appears, use the browser menu: \"Install app / Add to Home screen\".",
      installed: "Installed (running in app mode).",
      installReady: "Ready to install: tap \"Install app\".",
      installDismissed: "Install dismissed; you can still install later from the browser menu.",
      offline: "You are offline: showing cached data. Realtime spaces/charging cannot be judged (not available, not full).",
      online: "Back online, refreshing data...",
      push: "Subscribe to push",
      pushUnsub: "Unsubscribe from push",
      pushChecking: "Checking push status...",
      pushUnsupported: "This browser does not support Web Push (cannot_judge).",
      pushNotEnabled: "Push not enabled (cannot_judge): VAPID_PUBLIC_KEY is not configured on the server. No delivery is faked.",
      pushDenied: "Notification permission denied; not subscribed.",
      pushStored: "Subscription stored on the server. This is a subscription framework only; the server does not send pushes yet (nothing was delivered).",
      pushAlready: "Push subscription active (stored on the server; the server does not send pushes yet).",
      pushUnsubscribed: "Push subscription removed.",
      pushError: "Push operation failed",
      swUnsupported: "This browser does not support service workers; offline support cannot be judged (cannot_judge)."
    }
  };
  function lang() {
    var stored = null;
    try { stored = localStorage.getItem("taiwan-parking-ev-lang"); } catch (e) {}
    if (stored === "en" || stored === "zh") return stored;
    return /^en/i.test(document.documentElement.lang || "") ? "en" : "zh";
  }
  function t() { return I18N[lang()]; }
  function el(id) { return document.getElementById(id); }

  var deferredPrompt = null;
  var pushState = { key: "pushChecking", detail: "" };

  function renderStatic() {
    var x = t();
    if (el("t-pwa-h")) el("t-pwa-h").textContent = x.h;
    if (el("t-pwa-note")) el("t-pwa-note").textContent = x.note;
    if (el("install-btn")) el("install-btn").textContent = x.install;
    if (el("push-btn")) el("push-btn").textContent = x.push;
    if (el("push-unsub-btn")) el("push-unsub-btn").textContent = x.pushUnsub;
    renderInstall();
    renderPush();
    renderOnline();
  }
  function isStandalone() {
    return window.matchMedia("(display-mode: standalone)").matches ||
      window.navigator.standalone === true;
  }
  function renderInstall() {
    var btn = el("install-btn"), status = el("install-status");
    if (!btn || !status) return;
    if (isStandalone()) {
      btn.hidden = true;
      status.textContent = t().installed;
    } else if (deferredPrompt) {
      btn.hidden = false;
      status.textContent = t().installReady;
    } else {
      btn.hidden = true;
      status.textContent = t().installHint;
    }
  }
  function renderPush() {
    var status = el("push-status");
    if (!status) return;
    status.textContent = t()[pushState.key] + (pushState.detail ? " " + pushState.detail : "");
  }
  function setPush(key, detail) {
    pushState = { key: key, detail: detail || "" };
    renderPush();
  }
  function renderOnline() {
    var banner = el("offline-banner");
    if (!banner) return;
    if (navigator.onLine) {
      banner.hidden = true;
      banner.textContent = "";
    } else {
      banner.hidden = false;
      banner.textContent = t().offline;
    }
  }

  window.addEventListener("beforeinstallprompt", function (event) {
    event.preventDefault();
    deferredPrompt = event;
    renderInstall();
  });
  window.addEventListener("appinstalled", function () {
    deferredPrompt = null;
    renderInstall();
  });
  window.addEventListener("offline", renderOnline);
  window.addEventListener("online", function () {
    renderOnline();
    var banner = el("offline-banner");
    if (banner) { banner.hidden = false; banner.textContent = t().online; }
    setTimeout(renderOnline, 3000);
  });

  function urlBase64ToUint8Array(base64String) {
    var padding = "=".repeat((4 - (base64String.length % 4)) % 4);
    var base64 = (base64String + padding).replace(/-/g, "+").replace(/_/g, "/");
    var raw = window.atob(base64);
    var out = new Uint8Array(raw.length);
    for (var i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
    return out;
  }

  function pushSupported() {
    return "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
  }

  async function refreshPushState() {
    if (!pushSupported()) { setPush("pushUnsupported"); return; }
    try {
      var r = await fetch("/api/push/config");
      var cfg = await r.json();
      if (!cfg.enabled) { setPush("pushNotEnabled"); return; }
      var reg = await navigator.serviceWorker.ready;
      var sub = await reg.pushManager.getSubscription();
      setPush(sub ? "pushAlready" : "pushChecking");
      if (!sub) {
        var status = el("push-status");
        if (status) status.textContent = lang() === "en"
          ? "Push is enabled on the server; tap Subscribe to register this device (the server does not send pushes yet)."
          : "伺服器已啟用推播設定；點「訂閱推播」註冊此裝置（伺服器尚未外送推播）。";
      }
    } catch (e) {
      setPush("pushError", String(e && e.message || e));
    }
  }

  async function subscribePush() {
    if (!pushSupported()) { setPush("pushUnsupported"); return; }
    try {
      var r = await fetch("/api/push/config");
      var cfg = await r.json();
      if (!cfg.enabled || !cfg.vapid_public_key) { setPush("pushNotEnabled"); return; }
      var permission = await Notification.requestPermission();
      if (permission !== "granted") { setPush("pushDenied"); return; }
      var reg = await navigator.serviceWorker.ready;
      var sub = await reg.pushManager.getSubscription();
      if (!sub) {
        sub = await reg.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: urlBase64ToUint8Array(cfg.vapid_public_key)
        });
      }
      var resp = await fetch("/api/push/subscribe", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(sub.toJSON())
      });
      var v = await resp.json();
      if (!resp.ok || !v.ok) throw new Error(v.error || resp.status);
      /* Stored, not delivered: say exactly that. */
      setPush("pushStored");
    } catch (e) {
      setPush("pushError", String(e && e.message || e));
    }
  }

  async function unsubscribePush() {
    if (!pushSupported()) { setPush("pushUnsupported"); return; }
    try {
      var reg = await navigator.serviceWorker.ready;
      var sub = await reg.pushManager.getSubscription();
      if (sub) {
        var endpoint = sub.endpoint;
        await sub.unsubscribe();
        await fetch("/api/push/unsubscribe", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ endpoint: endpoint })
        });
      }
      setPush("pushUnsubscribed");
    } catch (e) {
      setPush("pushError", String(e && e.message || e));
    }
  }

  function init() {
    renderStatic();
    var installBtn = el("install-btn");
    if (installBtn) installBtn.addEventListener("click", async function () {
      if (!deferredPrompt) { renderInstall(); return; }
      deferredPrompt.prompt();
      var choice = await deferredPrompt.userChoice;
      deferredPrompt = null;
      if (choice && choice.outcome !== "accepted") {
        var status = el("install-status");
        if (status) status.textContent = t().installDismissed;
        installBtn.hidden = true;
      } else {
        renderInstall();
      }
    });
    if (el("push-btn")) el("push-btn").addEventListener("click", subscribePush);
    if (el("push-unsub-btn")) el("push-unsub-btn").addEventListener("click", unsubscribePush);
    var langSelect = el("lang");
    if (langSelect) langSelect.addEventListener("change", function () {
      /* Main script persists the choice first (registered earlier). */
      setTimeout(renderStatic, 0);
    });

    if (!("serviceWorker" in navigator)) {
      setPush("swUnsupported");
      return;
    }
    navigator.serviceWorker.register("/sw.js", { scope: "/" })
      .then(function () { return refreshPushState(); })
      .catch(function (e) { setPush("pushError", String(e && e.message || e)); });
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
