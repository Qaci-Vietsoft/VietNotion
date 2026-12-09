# scenario-coverage

Đối chiếu mọi `#### Scenario:` trong
`openspec/specs/<nhóm>/<capability>/spec.md` với các bài kiểm Rust trong
`vietnotion/`, để không có tình huống nào trong đặc tả thiếu bài kiểm tự động.

## Chạy

```sh
uv run --quiet tools/scenario-coverage/check.py
```

Không cần cài gì thêm, script chỉ dùng thư viện chuẩn của Python. Chạy từ gốc repo.

Cờ có sẵn:

- `--allow-missing N`: tạm chấp nhận N tình huống chưa có bài kiểm mà vẫn thoát mã 0. Dùng khi
  mã nguồn còn đang xây dần, để CI không đỏ liên tục trước khi đủ bài kiểm.
- `--specs-dir`, `--rust-dir`: đổi đường dẫn specs/ hoặc vietnotion/ khi cần (mặc định đúng vị
  trí trong repo này).

Thoát mã khác 0 khi số tình huống thiếu bài kiểm vượt `--allow-missing` (mặc định 0). Khi
`vietnotion/` chưa tồn tại, script in rõ "chưa có mã nguồn" và coi như 0 bài kiểm tìm được,
không báo lỗi giả.

## Quy ước đặt tên test

Mỗi tình huống trong spec có một khóa ổn định:

```
<đường dẫn nhóm chức năng, "/" và "-" thành "_">__<tên tình huống bỏ dấu, gạch dưới>
```

Ví dụ scenario "Chuyển trang vào chính trang con của nó" trong
`specs/pages/page-tree/spec.md` có khóa:

```
pages_page_tree__chuyen_trang_vao_chinh_trang_con_cua_no
```

Bài kiểm Rust hiện thực tình huống đó phải đặt tên hàm đúng khóa này, dùng `#[test]` hoặc
`#[tokio::test]`:

```rust
#[tokio::test]
async fn pages_page_tree__chuyen_trang_vao_chinh_trang_con_cua_no() {
    // ...
}
```

Việc sinh khóa bỏ hết dấu tiếng Việt (kể cả "đ"/"Đ") và mọi dấu câu/khoảng trắng, chuẩn hoá
nhiều dạng Unicode của cùng một chữ về cùng một khóa. Khóa dùng toàn bộ tên tình huống trong
spec, không rút gọn, để tránh hai tình huống khác nhau vô tình trùng khóa.

Script quét toàn bộ `vietnotion/**/*.rs`: với mỗi `#[test]`/`#[tokio::test(...)]`, nó bỏ qua các
attribute khác đứng giữa (`#[should_panic]`, ...) rồi lấy tên hàm `fn`/`async fn` ngay sau đó
làm tên bài kiểm.

Không phải mọi bài kiểm cần khớp một tình huống (ví dụ test cho hàm phụ trợ nội bộ) — phần "Bài
kiểm không ứng với tình huống nào" trong kết quả chỉ để quan sát, không làm hỏng CI.

## Tự kiểm bộ sinh khóa

```sh
uv run --with pytest pytest tools/scenario-coverage/test_check.py
```

## Thêm vào CI (sau này)

Khi nhóm 1 (`openspec/changes/archive/2026-12-09-build-mvp/tasks.md`, đầu việc 1.4) dựng xong CI, thêm một
bước sau `cargo test`:

```sh
uv run --quiet tools/scenario-coverage/check.py --allow-missing <N>
```

Giảm `N` dần theo tiến độ các nhóm, về 0 khi đặc tả đã nghiệm thu xong (đầu việc 13.1 trong
`tasks.md`). Giữ `--allow-missing 0` sau đó để mọi scenario mới thêm vào spec buộc phải có bài
kiểm trước khi merge.
