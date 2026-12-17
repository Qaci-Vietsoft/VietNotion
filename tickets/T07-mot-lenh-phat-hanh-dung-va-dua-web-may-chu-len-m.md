# T07: Một lệnh phát hành: dựng và đưa web, máy chủ lên mạng

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Xong (bản 1.4)
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: agent; chưa chạy thật lần nào, PR #20 (đã merge)

## Mục tiêu

Bản 1.3 từng quên deploy web lên Pages vì merge vào main không tự deploy. Gom các bước (dựng Pages + wrangler, dựng ảnh máy chủ + đẩy GHCR + cập nhật Azure, kiểm /api/health) vào một script có kiểm tra.

## Xong khi

- [x] `deploy/release.sh <commit>`: dừng nếu cây làm việc bẩn hoặc commit không phải tag phát hành
- [x] In ảnh máy chủ đang chạy trước khi thay (đường lùi) và kiểm `/api/health` sau khi thay
- [x] Có `--dry-run`; tài liệu trong `deploy/README.md`

## Tệp liên quan

- `deploy/build-pages.sh`
- `deploy/README.md`
- `vietnotion/Dockerfile`
