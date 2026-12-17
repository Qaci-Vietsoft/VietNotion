# T15: AI tự điền cột trong bảng dữ liệu

- **Phase**: 3
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 1,5 ngày
- **Phụ thuộc**: T13
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Spec `ai/column-autofill` chưa có mã. Cột AI: tóm tắt, phân loại, trích thông tin từ nội dung dòng; luôn qua bước che PII.

## Xong khi

- [ ] Tạo cột AI với lời nhắc; điền cho dòng mới và dòng chọn
- [ ] Che PII trước khi gửi mô hình (dùng pii-shield), hiện 'văn bản đã gửi'
- [ ] Giới hạn số dòng mỗi lần, có huỷ; test

## Tệp liên quan

- `openspec/specs/ai/column-autofill/spec.md`
- `vietnotion/crates/pii-shield/`
- `vietnotion/crates/server/src/databases/`
