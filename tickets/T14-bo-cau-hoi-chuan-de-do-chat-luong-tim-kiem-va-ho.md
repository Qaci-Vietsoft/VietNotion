# T14: Bộ câu hỏi chuẩn để đo chất lượng tìm kiếm và hỏi đáp

- **Phase**: 3
- **Ai làm**: Cả hai
- **Trạng thái**: Đang làm (phần agent xong, chờ nhóm duyệt câu hỏi)
- **Ước lượng**: 1 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: agent soạn nháp câu hỏi và viết script; nhóm duyệt `tools/search-eval/cau_hoi.tsv`

## Mục tiêu

Chưa có cách đo 'tìm có trúng không'. Nhóm viết 50–100 câu hỏi tiếng Việt kèm trang đúng; agent viết script đo (Recall@k, MRR).

## Xong khi

- [ ] Tệp câu hỏi + đáp án (người viết, trên dữ liệu mẫu): agent đã soạn nháp 74 câu ở `tools/search-eval/cau_hoi.tsv`, chờ nhóm duyệt và thêm câu
- [x] Script đo in Recall@5, MRR; chạy được trong CI (agent): `vietnotion/crates/server/tests/search_quality.rs`, cách chạy ở `tools/search-eval/README.md`. Lúc lập: Recall@5 0,932, MRR 0,868; câu diễn đạt khác chỉ 0,750 / 0,625

## Tệp liên quan

- `tools/demo/seed.sql`
- `vietnotion/crates/search/`
