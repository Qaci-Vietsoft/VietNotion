# Đưa VietNotion lên mạng

Ba mảnh, mỗi mảnh một dịch vụ:

| Mảnh | Dịch vụ | Cấu hình |
|---|---|---|
| Giao diện web (React) | Cloudflare Pages | `deploy/pages/` (proxy `/api/*`, `_headers`), dựng bằng `deploy/build-pages.sh` |
| Máy chủ (Rust, axum) | Azure Container Apps, vùng Malaysia West | `vietnotion/Dockerfile`, ảnh private ở `ghcr.io/tuananhpham-ad/vietnotion-server` |
| Cơ sở dữ liệu | Neon Postgres (gói miễn phí), vùng Singapore | chỉ là `DATABASE_URL` |
| Đăng nhập | Firebase Auth (Google, email + mật khẩu) | `FIREBASE_PROJECT_ID` ở máy chủ, `VITE_FIREBASE_*` ở giao diện |

Trình duyệt chỉ nói chuyện với địa chỉ Pages. Hàm `functions/api/[[path]].js` chuyển mọi
`/api/*`, kể cả WebSocket cộng tác, sang máy chủ Azure, nên giao diện không cần CORS.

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

3. **Azure Container Apps** (gói Azure for Students chỉ cho tạo ở koreacentral, malaysiawest,
   eastasia, indiasouthcentral, japaneast; chọn malaysiawest vì gần Neon Singapore). Azure CLI chạy
   qua Docker: `az() { docker run --rm -v ~/.azure:/root/.azure mcr.microsoft.com/azure-cli az "$@"; }`.

   ```sh
   # ảnh amd64, biên dịch chéo trên Mac ARM
   cd vietnotion && docker buildx build --platform linux/amd64 --load -t vietnotion-server:amd64 .
   docker tag vietnotion-server:amd64 ghcr.io/tuananhpham-ad/vietnotion-server:<commit>
   docker push ghcr.io/tuananhpham-ad/vietnotion-server:<commit>     # token có write:packages

   az login --use-device-code
   az group create -n vietnotion-rg -l malaysiawest
   az containerapp env create -n vietnotion-env -g vietnotion-rg -l malaysiawest --logs-destination none
   az containerapp create -n vietnotion-server -g vietnotion-rg --environment vietnotion-env \
     --image ghcr.io/tuananhpham-ad/vietnotion-server:<commit> \
     --registry-server ghcr.io --registry-username tuananhpham-ad --registry-password <token chỉ read:packages> \
     --secrets database-url='<chuỗi Neon, bỏ -pooler>' \
     --env-vars DATABASE_URL=secretref:database-url FIREBASE_PROJECT_ID=<project> VIETNOTION_FAKE_AI=true LISTEN_ADDR=0.0.0.0:8080 \
     --ingress external --target-port 8080 --transport auto \
     --cpu 0.5 --memory 1.0Gi --min-replicas 0 --max-replicas 1
   ```

   `--max-replicas 1` là bắt buộc: phòng cộng tác thời gian thực giữ trong bộ nhớ một tiến trình.
   `--min-replicas 0` cho máy ngủ khi không ai dùng (nằm trong hạn mức miễn phí), lần mở đầu chờ vài giây.
   Chuỗi Neon dùng địa chỉ trực tiếp (không `-pooler`) vì di trú giữ khoá theo phiên.

4. **Cloudflare Pages** (từ thư mục `deploy/pages/`):

   ```sh
   wrangler login
   wrangler pages project create <tên-pages> --production-branch main
   ../build-pages.sh
   wrangler pages secret put BACKEND_URL --project-name <tên-pages>   # https://<fqdn của container app>
   wrangler pages deploy dist --project-name <tên-pages> --branch main
   ```

## Cập nhật về sau

- Sửa máy chủ: dựng và đẩy ảnh với tag commit mới, rồi `az containerapp update -n vietnotion-server -g vietnotion-rg --image ghcr.io/tuananhpham-ad/vietnotion-server:<commit>` (di trú chạy tự động khi máy khởi động).
- Sửa giao diện: `cd deploy/pages && ../build-pages.sh && wrangler pages deploy dist --project-name <tên-pages> --branch main`.

## Phát hành bằng một lệnh

Bản 1.3 từng quên đưa giao diện lên Pages vì merge vào `main` không tự deploy. `deploy/release.sh`
gom đủ các bước vào một lệnh có kiểm tra:

```sh
git checkout VietNotion-v1.4                 # script dựng từ cây làm việc nên phải đứng đúng tag
deploy/release.sh --dry-run VietNotion-v1.4  # xem trước: chỉ kiểm tra và in lệnh, không dựng/đẩy gì
deploy/release.sh VietNotion-v1.4            # chạy thật (hỏi xác nhận; thêm --yes để bỏ hỏi)
```

Thứ tự: kiểm tra an toàn → in ảnh máy chủ đang chạy → dựng + `wrangler pages deploy` →
`docker buildx` (linux/amd64) + `docker push` GHCR → `az containerapp update` → kiểm `/api/health`.

Script **dừng ngay** khi: `<commit>` không phải HEAD; cây làm việc bẩn (kể cả tệp lạ); commit không có
tag `VietNotion-vX.Y` (hoặc tag trên origin trỏ commit khác; tag chưa đẩy lên origin chỉ được bỏ qua ở
`--dry-run`); thiếu Docker/node, `.env.production`, hoặc chưa `az login`.

**Đường lùi**: trước khi thay, script in ảnh Azure đang chạy và sẵn câu lệnh lùi
(`az containerapp update ... --image <ảnh cũ>`). Nếu `/api/health` (qua địa chỉ Pages, tức đi hết
cả Function proxy tới Azure; thử 12 lần cách 10 giây vì máy ngủ) không đáp ứng, script thoát mã 1 và
in lại câu lệnh lùi đó. Giao diện lùi bằng cách rollback bản triển khai trong bảng điều khiển Pages.

Tuỳ chọn: `--skip-web`, `--skip-server`. Biến môi trường đổi mặc định: `PAGES_PROJECT`, `PAGES_URL`,
`IMAGE_REPO`, `AZ_RESOURCE_GROUP`, `AZ_APP`, `HEALTH_TRIES`, `WRANGLER`. Cần sẵn: `docker login ghcr.io`
(token `write:packages`), `az login` (lưu ở `~/.azure`), `wrangler login` hoặc `CLOUDFLARE_API_TOKEN`.
Bí mật không bao giờ nằm trong script hay tham số dòng lệnh.

## Thống kê sử dụng

Máy chủ ghi bảng `usage_daily` (ngày giờ Việt Nam · mã người dùng · tính năng · số lần), cộng trong bộ
nhớ rồi đổ xuống mỗi phút. Xem số liệu: `deploy/stats.sh` (số người dùng ngày/7 ngày/30 ngày, người mới,
theo ngày, theo tính năng, tỉ lệ quay lại sau 7 ngày); xuất CSV: `deploy/stats.sh csv > usage.csv`.
Lệnh lấy địa chỉ từ `STATS_DATABASE_URL` hoặc `NEON_TECH_URL` trong `.env`, chỉ đọc. Tính năng:
`mo_app` (mọi yêu cầu đã đăng nhập, dùng để đếm người), `doc_trang`, `soan_trang`, `bang_du_lieu`,
`tim_kiem`, `copilot`, `viet_ai`, `binh_luan`, `chia_se`, `mau`, `nhap_xuat`, `tep_dinh_kem`.

## AI bằng tài khoản đã đăng nhập trên máy (không cần API key)

Khi máy chủ chạy trên máy đã cài và đăng nhập Claude Code, Codex hoặc Gemini CLI (tự cài, chạy cục
bộ), đặt `VIETNOTION_LLM_CLI=claude` (hoặc `codex`, `gemini`). Copilot, viết tiếp, tóm tắt và dịch sẽ
dùng tài khoản đó; vẫn che định danh trước khi gửi, công cụ của AI bị tắt, chạy trong thư mục tạm rỗng.
`VIETNOTION_LLM_MODEL` (không bắt buộc) chọn mô hình. Biến này được ưu tiên hơn `VIETNOTION_LLM_URL`.
Máy chủ không tự cài hay đăng nhập: chạy `claude auth login`, `codex login` hoặc `gemini` trên máy đó
trước. Không dùng được cho bản trên Azure vì ở đó không có tài khoản nào đăng nhập. Thử thật:
`VIETNOTION_TEST_CLI=claude cargo test -p llm-gateway --test cli_live -- --ignored --nocapture`.
Theo hướng dẫn https://github.com/LongTG-VN/AI-connect-guide.

## Chưa có trên bản mạng

- Trợ lý AI chạy bằng mô hình giả định trước (`VIETNOTION_FAKE_AI=true`): chưa nối mô hình thật.
- Sơ đồ PlantUML đã có trong ảnh Docker (Java + `plantuml-1.2025.4.jar` cố định mã băm, chế độ
  `PLANTUML_SECURITY_PROFILE=SANDBOX`). Không dùng gói `plantuml` của Debian: bản 2020 đó không có
  chế độ bảo mật, `!include /etc/passwd` đọc được tệp máy chủ. Ảnh to thêm khoảng 300 MB; lần dựng
  đầu mỗi lần khởi động máy mất vài giây. Bản jar là GPL, chạy như lệnh ngoài chứ không liên kết
  vào máy chủ; nếu cần phát hành ảnh cho bên khác thì xem lại giấy phép ở `renderers.json`.

## Bản đang chạy (2026-12-14)

- Giao diện: https://vietnotion-qaci.pages.dev (Cloudflare Pages, project `vietnotion-qaci`)
- Máy chủ: container app `vietnotion-server`, nhóm `vietnotion-rg`, Azure for Students, vùng Malaysia West
- Firebase project: `vietnotion-1217c`; Neon: vùng AWS Singapore
