// Cloudflare Pages Function: chuyển mọi yêu cầu /api/* (kể cả WebSocket cộng tác) sang máy chủ
// VietNotion, để giao diện và API cùng một nguồn — trình duyệt không cần CORS.
// BACKEND_URL đặt trong cấu hình Pages, ví dụ https://vietnotion.fly.dev
export async function onRequest({ request, env }) {
  if (!env.BACKEND_URL) {
    return new Response("BACKEND_URL chưa được đặt cho Cloudflare Pages", { status: 503 });
  }
  const incoming = new URL(request.url);
  const target = new URL(incoming.pathname + incoming.search, env.BACKEND_URL);
  return fetch(new Request(target, request));
}
