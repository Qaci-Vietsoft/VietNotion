# T10: Xuất bản web có mật khẩu và hạn dùng

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Xuất bản ra web hiện là liên kết công khai không hạn. Thêm tuỳ chọn mật khẩu và ngày hết hạn.

## Xong khi

- [ ] Đặt/bỏ mật khẩu, đặt ngày hết hạn trong hộp thoại Chia sẻ
- [ ] Trang xuất bản hỏi mật khẩu; quá hạn thì báo hết hạn
- [ ] Mật khẩu lưu dạng băm; chống thử mật khẩu liên tục
- [ ] Test máy chủ

## Tệp liên quan

- `vietnotion/crates/server/src/publish.rs`
- `web/src/components/PublishSection.tsx`
