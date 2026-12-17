# T11: Cài VietNotion như app từ trình duyệt (PWA)

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Service worker đã có nhưng thiếu web manifest, nên trình duyệt/điện thoại chưa cho 'Thêm vào màn hình chính' đúng nghĩa.

## Xong khi

- [ ] Có `manifest.webmanifest` (tên, biểu tượng 192/512, màu theo VietSoft, `display: standalone`)
- [ ] Chrome và Safari iOS cài được, mở lên không có thanh địa chỉ
- [ ] Lighthouse PWA không báo lỗi cài đặt

## Tệp liên quan

- `web/index.html`
- `web/public/sw.js`
- `web/public/`
