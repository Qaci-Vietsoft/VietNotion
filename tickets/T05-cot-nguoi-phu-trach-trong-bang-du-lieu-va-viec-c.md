# T05: Cột Người phụ trách trong bảng dữ liệu và 'Việc của tôi'

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 1–1,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Bảng dữ liệu chưa có kiểu cột Người, nên chưa giao việc được. Thêm kiểu cột Người (chọn thành viên không gian), lọc 'là tôi', báo cho người được giao.

## Xong khi

- [ ] Kiểu cột Người: chọn một hoặc nhiều thành viên, hiện avatar chữ cái đầu
- [ ] Bộ lọc 'Người phụ trách là tôi' dùng được ở mọi kiểu xem; kanban nhóm theo người được
- [ ] Được giao thì có thông báo ở chuông
- [ ] Di trú mới (0029), test máy chủ và giao diện

## Tệp liên quan

- `vietnotion/crates/server/src/databases/kind.rs`
- `vietnotion/crates/server/src/databases/filter.rs`
- `vietnotion/migrations/`
- `web/src/components/`
