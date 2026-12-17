# T13: Tìm kiếm ngữ nghĩa: nhúng + vector + trộn RRF

- **Phase**: 3
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 2–3 ngày
- **Phụ thuộc**: T12
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Tìm hiện chỉ theo từ khoá (BM25, không dấu). Thêm tìm theo ý nghĩa và trộn hai kết quả, dùng chung cho Hỏi VietNotion.

## Xong khi

- [ ] Nhúng các đoạn khi lưu trang (chạy nền, không chặn lưu)
- [ ] Trộn BM25 + vector bằng RRF; vẫn lọc theo quyền
- [ ] Hỏi VietNotion dùng kết quả mới; có cờ tắt để quay về chỉ từ khoá
- [ ] Đo trên bộ câu hỏi của T14 trước/sau

## Tệp liên quan

- `vietnotion/crates/search/`
- `vietnotion/crates/server/src/assistant.rs`
