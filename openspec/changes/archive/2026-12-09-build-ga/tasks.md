# Tasks

Mỗi `#### Scenario:` trong `specs/` phải có một bài kiểm tự động mang tên dẫn chiếu tới
capability và scenario đó. Nhóm cuối chỉ dành cho kiểm tích hợp toàn hệ, không phải chỗ dồn
test của các nhóm trước.

Đợt GA. Chồng lên bản nền do `build-beta` để lại; không bắt đầu khi `build-beta` chưa lưu trữ.


## 1. Ghi âm và gỡ băng

- [ ] 1.1 Dựng khối ghi âm có xin quyền micro và giữ bản ghi khi mất mạng, kiểm bằng rớt mạng giữa chừng mà không mất tiếng
- [ ] 1.2 Gỡ băng tiếng Việt có dấu ở tiến trình nền, neo chữ theo mốc thời gian, kiểm bằng bấm vào câu thì phát đúng chỗ
- [ ] 1.3 Đưa chữ gỡ băng qua PII Shield trước khi gửi mô hình, kiểm bằng bản ghi có số điện thoại mà lưu lượng ra ngoài không chứa số đó


## 2. Chữ viết tay

- [ ] 2.1 Dựng khối viết tay lưu theo nét kèm bút và bút dạ quang, kiểm bằng mở trên máy khác thấy đúng vị trí, màu và độ dày
- [ ] 2.2 Cho cuộn trang khi vuốt ngón tay trên khối viết tay, kiểm bằng vuốt mà không sinh nét nào


## 3. Đọc chữ trong ảnh

- [ ] 3.1 Đọc chữ tiếng Việt trong ảnh ở tiến trình nền và đưa vào chỉ mục, kiểm bằng tìm không dấu ra đúng ảnh
- [ ] 3.2 Áp hàm kiểm quyền cho kết quả khớp trong ảnh, kiểm bằng người không có quyền không thấy trích đoạn


## 4. Nhúng khối VietNotion vào VietMail

- [ ] 4.1 Cấp cho VietMail cách nhúng khối VietNotion, kiểm bằng người nhận không có quyền thì khối không lộ nội dung
- [ ] 4.2 Kiểm thu hồi quyền làm tắt khối nhúng trong thư đã gửi


## 5. Web clipper từ VietBrowser

- [ ] 5.1 Nhận yêu cầu lưu từ VietBrowser và tạo trang giữ tiêu đề, chữ chính và địa chỉ gốc
- [ ] 5.2 Cho lưu riêng phần đang bôi đen
- [ ] 5.3 Tải ảnh của trang web về kho tệp, kiểm bằng gỡ trang gốc mà bản lưu vẫn đủ chữ và ảnh
- [ ] 5.4 Lọc bỏ mã kịch bản và khung nhúng khỏi nội dung lấy về, kiểm bằng lưu một trang có thẻ kịch bản mà bản lưu không chạy mã nào


## 6. Nghiệm thu đợt GA

- [ ] 6.1 Rà soát mọi scenario của đợt GA có bài kiểm tương ứng, kiểm bằng script đối chiếu fail khi thiếu
- [ ] 6.2 Đo chất lượng gỡ băng và đọc chữ trong ảnh trên bộ mẫu tiếng Việt có nhãn, kiểm bằng báo cáo sinh từ bộ mẫu
- [ ] 6.3 Chạy kiểm che định danh đầu cuối cho chữ gỡ băng và chữ đọc từ ảnh, kiểm bằng bắt lưu lượng ra ngoài không có định danh nào
