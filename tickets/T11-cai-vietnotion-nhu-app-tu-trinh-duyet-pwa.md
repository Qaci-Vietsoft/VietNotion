# T11: Cài VietNotion như app từ trình duyệt (PWA)

- **Phase**: 2
- **Ai làm**: Agent
- **Trạng thái**: Đang làm
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: Agent T11 / PR vào `main` từ nhánh `ticket/t11-pwa`

## Mục tiêu

Service worker đã có nhưng thiếu web manifest, nên trình duyệt/điện thoại chưa cho 'Thêm vào màn hình chính' đúng nghĩa.

## Xong khi

- [x] Có `manifest.webmanifest` (tên, biểu tượng 192/512, màu theo VietSoft, `display: standalone`)
- [ ] Chrome và Safari iOS cài được, mở lên không có thanh địa chỉ (Chrome: đạt tiêu chí cài theo Lighthouse; **Safari iOS thật chưa kiểm** — cần thử trên iPhone sau khi deploy)
- [x] Lighthouse PWA không báo lỗi cài đặt (Lighthouse 11 + Chromium: điểm PWA 1,0, `installable-manifest`, `maskable-icon`, `splash-screen`, `themed-omnibox` đều đạt)

## Tệp liên quan

- `web/index.html`
- `web/public/sw.js`
- `web/public/`
