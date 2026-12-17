# T14: Bộ câu hỏi chuẩn để đo chất lượng tìm kiếm và hỏi đáp

- **Phase**: 3
- **Ai làm**: Cả hai
- **Trạng thái**: Chưa làm
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Chưa có cách đo 'tìm có trúng không'. Nhóm viết 50–100 câu hỏi tiếng Việt kèm trang đúng; agent viết script đo (Recall@k, MRR).

## Xong khi

- [ ] Tệp câu hỏi + đáp án (người viết, trên dữ liệu mẫu)
- [ ] Script đo in Recall@5, MRR; chạy được trong CI (agent)

## Tệp liên quan

- `tools/demo/seed.sql`
- `vietnotion/crates/search/`
