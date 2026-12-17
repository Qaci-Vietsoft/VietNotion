# T10: Xuất bản web có mật khẩu và hạn dùng

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Xong
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: Agent (Claude) — PR ticket/t10-publish-password

## Mục tiêu

Xuất bản ra web hiện là liên kết công khai không hạn. Thêm tuỳ chọn mật khẩu và ngày hết hạn.

## Xong khi

- [x] Đặt/bỏ mật khẩu, đặt ngày hết hạn trong hộp thoại Chia sẻ
- [x] Trang xuất bản hỏi mật khẩu; quá hạn thì báo hết hạn
- [x] Mật khẩu lưu dạng băm; chống thử mật khẩu liên tục
- [x] Test máy chủ

## Tệp liên quan

- `vietnotion/crates/server/src/publish.rs`
- `web/src/components/PublishSection.tsx`
