# VietNotion Web Clipper

Lưu trang web đang xem (hoặc phần đang bôi đen) vào VietNotion. Có hai cách:

1. **Tiện ích Chrome / Edge / Brave** (thư mục này, đáng tin cậy nhất): `chrome://extensions` →
   bật *Developer mode* → *Load unpacked* → chọn thư mục `tools/clipper`. Mở popup, điền địa chỉ
   VietNotion, **token API quyền ghi** và mã không gian một lần; các lần sau chỉ bấm *Lưu trang này*.
2. **Bookmarklet**: trong VietNotion mở *🔌 Tích hợp → Web clipper* rồi kéo nút vào thanh dấu trang.
   Một số trang chặn bookmarklet bằng CSP; khi đó dùng tiện ích.

Token tạo ở *🔌 Tích hợp → Token API*. Tiện ích và bookmarklet chỉ gửi `POST /api/clip` với tiêu đề,
địa chỉ và chữ đã trích; máy chủ VietNotion không tự tải trang web nào.
