/*
 * Giữ vỏ ứng dụng (HTML, JS, CSS) để mở lại được VietNotion khi mất mạng (WBS O-1).
 *
 * Luôn hỏi mạng trước, chỉ dùng bản lưu khi mạng hỏng: có mạng thì người dùng luôn chạy bản
 * mới nhất, không bao giờ kẹt ở giao diện cũ. Không đụng tới `/api/*` — dữ liệu trang được
 * lưu riêng theo người dùng trong IndexedDB (`src/offline.ts`) và xoá khi thoát.
 */
const CACHE = "vietnotion-shell-v1";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin || url.pathname.startsWith("/api/")) {
    return;
  }
  event.respondWith(
    fetch(request)
      .then((response) => {
        if (response.ok) {
          const copy = response.clone();
          caches.open(CACHE).then((cache) => cache.put(request, copy));
        }
        return response;
      })
      .catch(async () => {
        const cached = await caches.match(request);
        if (cached) return cached;
        // Mở thẳng một đường dẫn trong ứng dụng lúc mất mạng: trả vỏ ứng dụng.
        if (request.mode === "navigate") return (await caches.match("/")) ?? Response.error();
        return Response.error();
      }),
  );
});
