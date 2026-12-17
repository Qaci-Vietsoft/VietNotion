# T02: Nâng thư viện Rust có lỗ hổng (zip, lopdf/printpdf, quick-xml, jsonwebtoken)

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Xong (chờ merge)
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: Agent (Claude) / PR ticket/t02-rust-deps

## Mục tiêu

Lần quét V-Eco (SCAN.md bên repo anh Thành) còn lỗ hổng thật ở máy chủ: `zip` 2.6.1, `lopdf` 0.31 (qua `printpdf`), `quick-xml` 0.37.5, `jsonwebtoken` 9.3.1, `rsa` 0.9.10.

## Xong khi

- [x] Nâng lên bản đã vá (hoặc ghi rõ bản nào chưa có bản vá và vì sao giữ) — zip 9.9.0, printpdf 0.13.2 (lopdf 0.47), quick-xml 0.42.0, jsonwebtoken 10.4.0, rsa dev-dep 0.10.0. `rsa 0.9.10` còn trong Cargo.lock nhưng chỉ do `sqlx-mysql` (không biên dịch, không có bản vá trong nhánh 0.9)
- [x] `cargo test --workspace`, `cargo clippy -- -D warnings` sạch
- [x] Nhập/xuất ZIP, xuất PDF, đăng nhập Firebase vẫn chạy (test có sẵn + thử tay) — test tự động đủ; Firebase thật chưa thử (xem PR)
- [x] Ghi lại kết quả quét mới trong mô tả PR

## Tệp liên quan

- `vietnotion/Cargo.toml`
- `vietnotion/Cargo.lock`
- `vietnotion/crates/server/src/search_data/archive.rs`
- `vietnotion/crates/server/src/search_data/export.rs`
