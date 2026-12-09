# app-interop Specification

## Purpose

**Đợt:** Beta cho phần VietCalendar; GA cho phần VietMail

Hai chiều nối với các ứng dụng khác trong F-Eco: lấy thông tin cuộc họp từ VietCalendar vào
trang, và nhúng khối VietNotion vào thư VietMail. Tương ứng phần "Meeting details lấy từ
VietCalendar" của dòng Insert và phần "nhúng khối VietNotion vào VietMail" của dòng Liên kết.

## Requirements

### Requirement: Chèn thông tin cuộc họp từ VietCalendar

Hệ thống SHALL cho phép chèn một khối thông tin cuộc họp lấy từ VietCalendar, gồm tên cuộc họp,
thời gian và danh sách người tham dự, dưới quyền của người đang soạn.

#### Scenario: Chèn cuộc họp sắp tới
- **WHEN** người dùng chọn một cuộc họp của mình trong danh sách lấy từ VietCalendar
- **THEN** khối được chèn với tên, thời gian và người tham dự của cuộc họp đó

#### Scenario: Cuộc họp của người khác
- **WHEN** người dùng xin chèn một cuộc họp mà họ không được mời
- **THEN** hệ thống từ chối và không lộ tên hay người tham dự của cuộc họp đó

#### Scenario: VietCalendar không trả lời
- **WHEN** VietCalendar không trả lời trong hạn thời gian đã đặt
- **THEN** trình soạn thảo báo chưa lấy được danh sách và trang vẫn soạn thảo bình thường

### Requirement: Một hàm kiểm quyền dùng chung

Mọi lời gọi từ VietCalendar và VietMail MUST đi qua cùng hàm kiểm quyền với API và tìm kiếm.

#### Scenario: Thu hồi quyền xem thì khối nhúng tắt theo
- **WHEN** quyền xem trang gốc của một người nhận bị thu hồi
- **THEN** lần mở thư tiếp theo khối không còn hiện nội dung trang

### Requirement: Nhúng khối VietNotion vào VietMail

Hệ thống SHALL cấp cho VietMail một cách nhúng khối VietNotion vào thư, trong đó khối hiện nội
dung mới nhất cho người nhận có quyền xem.

#### Scenario: Người nhận có quyền xem
- **WHEN** người nhận thư có quyền xem trang gốc mở thư chứa khối nhúng
- **THEN** khối hiện nội dung mới nhất của trang gốc

#### Scenario: Người nhận không có quyền xem
- **WHEN** người nhận thư không có quyền xem trang gốc
- **THEN** khối hiện lời nhắn xin quyền và không lộ nội dung trang
