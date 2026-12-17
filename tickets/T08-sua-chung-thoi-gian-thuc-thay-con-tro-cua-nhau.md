# T08: Sửa chung thời gian thực, thấy con trỏ của nhau

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 2–3 ngày
- **Phụ thuộc**: T01
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Hiện chỉ thấy ai đang mở trang, thay đổi của người khác hiện sau khi họ lưu (~1 giây). Cần gõ là hiện ngay và thấy con trỏ, vùng chọn của người khác.

## Xong khi

- [ ] Hai người gõ cùng một đoạn không mất chữ (CRDT, ví dụ Yjs qua kênh WebSocket sẵn có)
- [ ] Thấy con trỏ và tên người khác, màu riêng từng người
- [ ] Mất mạng rồi nối lại vẫn gộp đúng; quyền chỉ xem thì không gửi được thay đổi
- [ ] Test máy chủ và test hai trình duyệt

## Tệp liên quan

- `vietnotion/crates/server/src/collab/`
- `web/src/presence.ts`
- `web/src/components/PageEditor.tsx`
