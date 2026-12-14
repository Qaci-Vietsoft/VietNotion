# Đưa VietNotion lên mạng

Ba mảnh, mỗi mảnh một dịch vụ:

| Mảnh | Dịch vụ | Cấu hình |
|---|---|---|
| Giao diện web (React) | Cloudflare Pages | `deploy/pages/` (proxy `/api/*`, `_headers`), dựng bằng `deploy/build-pages.sh` |
| Máy chủ (Rust, axum) | Fly.io, vùng Singapore | `vietnotion/Dockerfile`, `vietnotion/fly.toml` |
| Cơ sở dữ liệu | Neon Postgres (gói miễn phí), vùng Singapore | chỉ là `DATABASE_URL` |
| Đăng nhập | Firebase Auth (Google, email + mật khẩu) | `FIREBASE_PROJECT_ID` ở máy chủ, `VITE_FIREBASE_*` ở giao diện |

Trình duyệt chỉ nói chuyện với địa chỉ Pages. Hàm `functions/api/[[path]].js` chuyển mọi
`/api/*`, kể cả WebSocket cộng tác, sang máy chủ Fly, nên giao diện không cần CORS.

## Đăng nhập

Firebase chỉ chứng minh danh tính. Trình duyệt lấy ID token rồi gửi `POST /api/auth/login`
với `{"id_token"}`; máy chủ kiểm chữ ký bằng khóa công khai của Google, `aud` và `iss` đúng
project, còn hạn và **email đã xác minh**, rồi mở phiên của chính VietNotion như trước. Định
danh người dùng là email viết thường: thêm thành viên vào không gian làm việc bằng email, và
người đó phải đăng nhập ít nhất một lần trước khi được thêm.

Khi `FIREBASE_PROJECT_ID` có giá trị, đăng nhập gõ tên (`VIETNOTION_DEV_AUTH`) luôn tắt.
Bản chạy ở máy không đặt biến này nên vẫn dùng đăng nhập gõ tên như cũ.

## Làm một lần

1. **Neon**: tạo project vùng AWS Singapore, chép chuỗi kết nối (có `sslmode=require`).
2. **Firebase**: tạo project, Authentication → bật Google và Email/Password; Settings →
   Authorized domains → thêm `<tên-pages>.pages.dev`. Project settings → thêm Web app → chép
   `apiKey`, `authDomain`, `projectId`, `appId` vào `deploy/pages/.env.production`:

   ```sh
   VITE_FIREBASE_API_KEY=...
   VITE_FIREBASE_AUTH_DOMAIN=<project>.firebaseapp.com
   VITE_FIREBASE_PROJECT_ID=<project>
   VITE_FIREBASE_APP_ID=...
   ```

3. **Fly.io** (từ thư mục `vietnotion/`):

   ```sh
   fly auth login
   fly launch --no-deploy --copy-config --name <tên-app> --region sin
   fly secrets set DATABASE_URL='<chuỗi Neon>' FIREBASE_PROJECT_ID=<project>
   fly deploy
   curl https://<tên-app>.fly.dev/api/health
   ```

4. **Cloudflare Pages** (từ thư mục `deploy/pages/`):

   ```sh
   wrangler login
   wrangler pages project create <tên-pages> --production-branch main
   ../build-pages.sh
   wrangler pages secret put BACKEND_URL --project-name <tên-pages>   # https://<tên-app>.fly.dev
   wrangler pages deploy dist --project-name <tên-pages> --branch main
   ```

## Cập nhật về sau

- Sửa máy chủ: `cd vietnotion && fly deploy` (di trú chạy tự động khi máy khởi động).
- Sửa giao diện: `cd deploy/pages && ../build-pages.sh && wrangler pages deploy dist --project-name <tên-pages> --branch main`.

## Chưa có trên bản mạng

- Trợ lý AI chạy bằng mô hình giả định trước (`VIETNOTION_FAKE_AI=true`): chưa nối mô hình thật.
- Sơ đồ PlantUML cần Java + `plantuml` trong ảnh Docker; ảnh hiện không có, nên khối PlantUML báo
  không dựng được. Mermaid chạy trong trình duyệt nên vẫn dùng được.
