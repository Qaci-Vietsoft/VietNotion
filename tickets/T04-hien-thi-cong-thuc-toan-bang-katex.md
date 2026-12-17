# T04: Hiển thị công thức toán bằng KaTeX

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Xong
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: Agent (Claude) / PR vào `main` từ nhánh `ticket/t04-katex`

## Mục tiêu

Khối công thức hiện chỉ lưu và kiểm LaTeX, hiển thị dạng chữ thô. Cần hiển thị công thức thật trong trang, xuất HTML/PDF cũng hiện đúng.

## Xong khi

- [x] Khối công thức hiện công thức đã dựng; bấm vào thì sửa LaTeX
- [x] LaTeX sai thì báo lỗi ngay tại khối, không làm vỡ trang
- [x] KaTeX tải lười, phông chữ phục vụ từ chính máy chủ (không gọi CDN)
- [x] Xuất HTML/PDF có công thức đúng; có test

## Tệp liên quan

- `web/src/editor/blocks.tsx`
- `vietnotion/crates/server/src/pages/math.rs`
- `vietnotion/crates/server/src/search_data/export.rs`
