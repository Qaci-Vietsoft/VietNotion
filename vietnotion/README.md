# VietNotion

Không gian mã nguồn sản phẩm VietNotion (Rust workspace). Đặc tả đầy đủ nằm ở [openspec/specs/](../openspec/specs/); kế hoạch thực thi từng đợt nằm trong [openspec/changes/archive/](../openspec/changes/archive/).

## Các crate và thành phần chính

- **`crates/server`** (`vietnotion-server`): HTTP server bằng `axum`, công cụ di trú `migrate`, ranh giới xác thực `AuthProvider` (`DevAuthProvider` chỉ bật khi `VIETNOTION_DEV_AUTH=true`), hàm kiểm quyền dùng chung (`effective_role` / `authorize` trong `permissions.rs`), các route trang/tìm kiếm/xuất có lớp bảo vệ bắt buộc, và trang tĩnh tại `static/`.
- **`crates/vn-text`** (`vn-text`): chuẩn hóa văn bản tiếng Việt (NFC, bỏ dấu, `đ` → `d`, số đọc bằng chữ → chữ số, ghép dãy số qua ranh giới câu, xử lý NFD và ký tự vô hình) có giữ ánh xạ vị trí byte về bản gốc.
- **`crates/pii-shield`** (`pii-shield`): lớp che định danh nhiều tầng (CCCD, MST, BHXH, SĐT, biển số xe, email, tên người, trait `UncertainRecognizer`), bảng ánh xạ chỉ nằm trong bộ nhớ phiên, khôi phục có kiểm quyền, fail-closed khi lỗi, công cụ đo `pii-shield-report`, và bộ kiểm thử đối kháng `tests/red_team.rs`.
- **`migrations/`**: các bản di trú SQLx (`0001_init`, `0002_workspaces_permissions`, `0003_page_data`).

## Chạy toàn bộ ở máy cá nhân

Yêu cầu trước: Rust (`cargo`), Docker với `docker compose`.

1. Sao chép biến môi trường mẫu, sửa mật khẩu nếu muốn:

   ```sh
   cp .env.example .env
   ```

2. Bật PostgreSQL (chỉ nghe trên `127.0.0.1`):

   ```sh
   docker compose up -d --wait
   ```

3. Nạp biến môi trường vào shell hiện tại:

   ```sh
   set -a && source .env && set +a
   ```

4. Chạy di trú lược đồ lên bản mới nhất:

   ```sh
   cargo run --bin migrate -- up
   ```

5. Chạy server (mặc định `127.0.0.1:3000`, đổi bằng `LISTEN_ADDR`; thêm `VIETNOTION_DEV_AUTH=true` nếu cần thử API đăng nhập phát triển):

   ```sh
   cargo run --bin server
   ```

6. Kiểm tra server và cơ sở dữ liệu:

   ```sh
   curl http://127.0.0.1:3000/api/health
   # {"status":"ok","database":"connected"}
   ```

   Mở `http://127.0.0.1:3000/` trên trình duyệt để dùng giao diện web.

   Giao diện cần đăng nhập phát triển, nên chạy server với `VIETNOTION_DEV_AUTH=true`:

   ```sh
   VIETNOTION_DEV_AUTH=true cargo run --bin server
   ```

## Giao diện web

Mã nguồn ở [`../web/`](../web/README.md) (React + TipTap). Bản dựng ghi thẳng vào
`crates/server/static/` và thư mục đó được commit, nên server chạy được mà không cần Node.
Dựng lại sau khi sửa giao diện:

```sh
cd ../web && npm ci && npm run build
```

## Công cụ di trú

`cargo run --bin migrate -- up` chạy mọi di trú trong `migrations/` chưa áp dụng.
`cargo run --bin migrate -- down` lùi lại đúng một di trú gần nhất. Cả hai đều cần `DATABASE_URL`.

## Kiểm tự động và xác minh

```sh
docker compose up -d --wait
set -a && source .env && set +a
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release --bin pii-shield-report
```

Hoặc chạy trọn bộ xác minh 4 tầng (Functional, System, UI/UX, Red-Team) từ gốc repo:

```sh
uv run --quiet tools/verify/verify.py
```

Một số bài kiểm cần PostgreSQL đang chạy; nếu thiếu `DATABASE_URL`, các bài đó tự bỏ qua và in lý do ra `stderr`.

## Sự cố thường gặp

Nếu `cargo build`/`cargo test` trên macOS báo lỗi liên kết dạng `tapi error: malformed file` hay `unknown architecture` từ `ld`, SDK mặc định của Xcode Command Line Tools trên máy đang hỏng. Trỏ sang SDK khác đang có trước khi chạy `cargo`:

```sh
export SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk
```

(Dùng `ls /Library/Developer/CommandLineTools/SDKs/` để xem SDK nào có trên máy.)

## Cấu trúc

```text
vietnotion/
  Cargo.toml              # workspace gồm server, vn-text, pii-shield
  Cargo.lock              # lockfile dùng chung toàn workspace
  docker-compose.yml      # PostgreSQL 17 chỉ nghe 127.0.0.1:5432
  migrations/             # 0001_init, 0002_workspaces_permissions, 0003_page_data
  crates/
    server/
      build.rs
      src/
        main.rs           # binary "server": axum + trang tĩnh + /api/health + auth/data routes
        bin/migrate.rs    # binary "migrate": chạy/lùi di trú
        lib.rs            # router, AppState, AuthProvider wiring, migrations
        auth.rs           # trait AuthProvider và DevAuthProvider (opt-in)
        permissions.rs    # effective_role, authorize, remove_member + audit log
        data.rs           # page, block, retrieval, export routes đi qua hàm kiểm quyền
        error.rs          # ánh xạ ApiError
      static/             # trang tĩnh phục vụ ở "/"
      tests/              # health, migrations, auth, inheritance, permissions, workspaces_permissions
    vn-text/
      src/                # normalize, fold, digits (giữ byte-offset mapping)
    pii-shield/
      src/                # patterns, recognizers, session vault, shield, dataset, eval
      src/bin/report.rs   # binary "pii-shield-report"
      tests/              # spec_scenarios.rs (14 scenarios), red_team.rs (6 adversarial tests)
```
