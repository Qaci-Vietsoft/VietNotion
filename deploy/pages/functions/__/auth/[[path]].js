// Cloudflare Pages Function: chuyển /__/auth/* (trang xử lý đăng nhập và iframe của Firebase) sang
// <project>.firebaseapp.com, để đăng nhập Google kiểu chuyển trang chạy cùng nguồn với giao diện
// trong ứng dụng máy tính. FIREBASE_AUTH_HOST mặc định là project của VietNotion.
export async function onRequest({ request, env }) {
  const host = env.FIREBASE_AUTH_HOST || "vietnotion-1217c.firebaseapp.com";
  const incoming = new URL(request.url);
  const target = new URL(incoming.pathname + incoming.search, `https://${host}`);
  return fetch(new Request(target, request));
}
