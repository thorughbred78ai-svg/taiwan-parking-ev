/* taiwan-parking-ev service worker (PWA offline + Web Push framework).
 * Creator: HHHuang. License: MIT.
 * Strategy:
 *  - App shell: precached on install (cache-first / stale-while-revalidate).
 *  - GET /api/*: stale-while-revalidate (serve cached copy immediately,
 *    refresh in the background). Requests carrying TDX key headers are
 *    network-only and never cached. Offline with no cache returns an
 *    honest 503 JSON (ok:false), never fabricated data.
 *  - Navigations: network-first; "/" falls back to the cached shell,
 *    other routes fall back to /offline.html.
 *  - Push: displays notifications delivered by a push service. The server
 *    only stores subscriptions and does not send pushes yet; when VAPID is
 *    not configured the UI honestly reports cannot_judge / not enabled.
 */
"use strict";

var VERSION = "v1.2.0";
var SHELL_CACHE = "taiwan-parking-ev-shell-" + VERSION;
var API_CACHE = "taiwan-parking-ev-api-" + VERSION;
var RUNTIME_CACHE = "taiwan-parking-ev-runtime-" + VERSION;
var SHELL_URLS = [
  "/",
  "/offline.html",
  "/manifest.webmanifest",
  "/pwa.js",
  "/icons/icon-192.png",
  "/icons/icon-512.png",
  "/icons/maskable-512.png",
  "/icons/apple-touch-icon.png"
];
/* Map library CDN assets: best-effort precache so the shell can render
 * offline; a failure here must not fail installation. */
var CDN_URLS = [
  "https://unpkg.com/maplibre-gl@4.7.1/dist/maplibre-gl.css",
  "https://unpkg.com/maplibre-gl@4.7.1/dist/maplibre-gl.js"
];

self.addEventListener("install", function (event) {
  event.waitUntil(
    caches.open(SHELL_CACHE).then(function (cache) {
      return cache.addAll(SHELL_URLS).then(function () {
        return Promise.allSettled(CDN_URLS.map(function (u) { return cache.add(u); }));
      });
    }).then(function () { return self.skipWaiting(); })
  );
});

self.addEventListener("activate", function (event) {
  var keep = [SHELL_CACHE, API_CACHE, RUNTIME_CACHE];
  event.waitUntil(
    caches.keys().then(function (names) {
      return Promise.all(names.map(function (name) {
        return keep.indexOf(name) >= 0 ? null : caches.delete(name);
      }));
    }).then(function () { return self.clients.claim(); })
  );
});

self.addEventListener("message", function (event) {
  if (event.data && event.data.type === "SKIP_WAITING") self.skipWaiting();
});

function offlineApiResponse() {
  return new Response(JSON.stringify({
    ok: false,
    error: "offline: no cached response / 離線且無快取資料",
    offline: true,
    status: "cannot_judge"
  }), { status: 503, headers: { "Content-Type": "application/json; charset=utf-8" } });
}

function staleWhileRevalidate(event, cacheName) {
  return caches.open(cacheName).then(function (cache) {
    return cache.match(event.request).then(function (cached) {
      var network = fetch(event.request).then(function (response) {
        if (response && (response.ok || response.type === "opaque")) {
          cache.put(event.request, response.clone());
        }
        return response;
      }).catch(function (err) {
        if (cached) return cached;
        throw err;
      });
      /* Keep the worker alive until the background refresh settles. */
      event.waitUntil(network.catch(function () {}));
      return cached || network;
    });
  });
}

self.addEventListener("fetch", function (event) {
  var req = event.request;
  if (req.method !== "GET") return; /* POSTs (push subscribe, TDX check): network only */
  var url = new URL(req.url);

  if (url.origin === self.location.origin && url.pathname.indexOf("/api/") === 0) {
    /* Never cache responses to requests carrying user TDX keys. */
    if (req.headers.get("X-Tdx-Client-Id") || req.headers.get("X-Tdx-Client-Secret")) return;
    event.respondWith(
      staleWhileRevalidate(event, API_CACHE).catch(function () { return offlineApiResponse(); })
    );
    return;
  }

  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req).then(function (response) {
        if (url.pathname === "/" && response.ok) {
          var copy = response.clone();
          caches.open(SHELL_CACHE).then(function (cache) { cache.put("/", copy); });
        }
        return response;
      }).catch(function () {
        if (url.pathname === "/") {
          return caches.match("/").then(function (cached) {
            return cached || caches.match("/offline.html");
          });
        }
        return caches.match("/offline.html");
      })
    );
    return;
  }

  if (url.origin === self.location.origin) {
    event.respondWith(staleWhileRevalidate(event, SHELL_CACHE));
    return;
  }

  /* Cross-origin: cache only the pinned map-library CDN assets.
   * Map tiles/styles stay network-only (freshness and storage size). */
  if (url.hostname === "unpkg.com") {
    event.respondWith(staleWhileRevalidate(event, RUNTIME_CACHE));
  }
});

self.addEventListener("push", function (event) {
  var data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch (e) {
    data = { body: event.data ? event.data.text() : "" };
  }
  var title = data.title || "台灣停車與電動車充電 / Taiwan Parking & EV Charging";
  var options = {
    body: data.body || "",
    icon: "/icons/icon-192.png",
    badge: "/icons/icon-192.png",
    tag: data.tag || "taiwan-parking-ev",
    data: { url: data.url || "/" }
  };
  event.waitUntil(self.registration.showNotification(title, options));
});

self.addEventListener("notificationclick", function (event) {
  event.notification.close();
  var target = (event.notification.data && event.notification.data.url) || "/";
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then(function (list) {
      for (var i = 0; i < list.length; i++) {
        if ("focus" in list[i]) {
          if ("navigate" in list[i]) list[i].navigate(target);
          return list[i].focus();
        }
      }
      return self.clients.openWindow(target);
    })
  );
});

self.addEventListener("pushsubscriptionchange", function (event) {
  var key = event.oldSubscription && event.oldSubscription.options
    ? event.oldSubscription.options.applicationServerKey : null;
  if (!key) return;
  event.waitUntil(
    self.registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key })
      .then(function (sub) {
        return fetch("/api/push/subscribe", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(sub.toJSON())
        });
      })
      .catch(function () { /* honest no-op: UI re-checks subscription state */ })
  );
});
