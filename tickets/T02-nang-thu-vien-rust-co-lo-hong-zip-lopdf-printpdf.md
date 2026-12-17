# T02: Nâng thư viện Rust có lỗ hổng (zip, lopdf/printpdf, quick-xml, jsonwebtoken)

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Lần quét V-Eco (SCAN.md bên repo anh Thành) còn lỗ hổng thật ở máy chủ: `zip` 2.6.1, `lopdf` 0.31 (qua `printpdf`), `quick-xml` 0.37.5, `jsonwebtoken` 9.3.1, `rsa` 0.9.10.

## Xong khi

- [ ] Nâng lên bản đã vá (hoặc ghi rõ bản nào chưa có bản vá và vì sao giữ)
- [ ] `cargo test --workspace`, `cargo clippy -- -D warnings` sạch
- [ ] Nhập/xuất ZIP, xuất PDF, đăng nhập Firebase vẫn chạy (test có sẵn + thử tay)
- [ ] Ghi lại kết quả quét mới trong mô tả PR

## Tệp liên quan

- `vietnotion/Cargo.toml`
- `vietnotion/Cargo.lock`
- `vietnotion/crates/server/src/search_data/archive.rs`
- `vietnotion/crates/server/src/search_data/export.rs`
