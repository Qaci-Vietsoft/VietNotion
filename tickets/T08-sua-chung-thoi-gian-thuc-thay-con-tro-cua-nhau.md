# T08: Sửa chung thời gian thực, thấy con trỏ của nhau

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Xong (chờ duyệt PR; giao diện con trỏ chờ T09)
- **Ước lượng**: 2–3 ngày
- **Phụ thuộc**: T01
- **Người nhận / PR**: Agent / PR `ticket/t08-sua-chung` (xem GitHub)

## Mục tiêu

Hiện chỉ thấy ai đang mở trang, thay đổi của người khác hiện sau khi họ lưu (~1 giây). Cần gõ là hiện ngay và thấy con trỏ, vùng chọn của người khác.

## Xong khi

- [x] Hai người gõ cùng một đoạn không mất chữ (CRDT, ví dụ Yjs qua kênh WebSocket sẵn có)
- [x] Thấy con trỏ và tên người khác, màu riêng từng người (kiểu mặc định, chờ T09)
- [x] Mất mạng rồi nối lại vẫn gộp đúng; quyền chỉ xem thì không gửi được thay đổi
- [ ] Test máy chủ và test hai trình duyệt (test máy chủ + test máy khách Yjs đã có; hai trình duyệt mới thử tay qua trình duyệt Orca, chưa có test tự động)

## Tệp liên quan

- `vietnotion/crates/server/src/collab/`
- `web/src/presence.ts`
- `web/src/components/PageEditor.tsx`
