# offline-sync Specification

## Purpose

**Đợt:** MVP

Đọc và sửa khi không có mạng, rồi đồng bộ phần thay đổi khi có mạng trở lại.
Tương ứng dòng "Dùng ngoại tuyến, đồng bộ khi có mạng".

## Requirements

### Requirement: Mở và sửa được khi mất mạng

Hệ thống SHALL cho người dùng mở và sửa những trang đã tải về máy khi không có mạng, và SHALL
nêu rõ trạng thái đang ngoại tuyến.

#### Scenario: Mở trang đã xem khi mất mạng
- **WHEN** người dùng mở lại một trang đã xem trước đó trong lúc mất mạng
- **THEN** nội dung trang hiện ra và sửa được

#### Scenario: Mở trang chưa tải về
- **WHEN** người dùng mở một trang chưa từng tải về trong lúc mất mạng
- **THEN** hệ thống nêu rõ trang chưa có sẵn ngoại tuyến thay vì hiện trang trống

### Requirement: Chỉ gửi phần thay đổi khi có mạng lại

Hệ thống SHALL gửi lên server phần đã thay đổi khi mạng trở lại, và MUST giữ hàng đợi thay đổi
qua các lần đóng mở ứng dụng.

#### Scenario: Có mạng trở lại
- **WHEN** mạng trở lại sau khi người dùng đã sửa ngoại tuyến
- **THEN** thay đổi được gửi lên và trang trên server có nội dung mới

#### Scenario: Đóng ứng dụng khi còn thay đổi chưa gửi
- **WHEN** người dùng đóng ứng dụng trong lúc còn thay đổi chưa gửi rồi mở lại
- **THEN** các thay đổi đó vẫn còn và được gửi khi có mạng

### Requirement: Server kiểm lại quyền với mọi thay đổi ngoại tuyến

Hệ thống MUST kiểm quyền ở server khi nhận thay đổi làm ngoại tuyến, và MUST từ chối thay đổi
trên trang mà người dùng đã mất quyền sửa.

#### Scenario: Mất quyền trong lúc ngoại tuyến
- **GIVEN** người dùng sửa một trang khi đang ngoại tuyến
- **WHEN** quyền sửa của người đó đã bị thu hồi trước lúc đồng bộ
- **THEN** server từ chối thay đổi và báo cho người dùng biết phần nào không được chấp nhận

#### Scenario: Xóa bản lưu trên máy khi mất quyền
- **WHEN** người dùng mất quyền xem một trang
- **THEN** bản lưu trên máy của trang đó bị xóa ở lần đồng bộ kế tiếp

### Requirement: Nêu rõ phần chưa dùng được ngoại tuyến

Hệ thống SHALL nêu rõ những tính năng chưa dùng được khi ngoại tuyến thay vì để thao tác thất
bại không lời giải thích.

#### Scenario: Mở bảng dữ liệu khi ngoại tuyến ở giai đoạn đầu
- **WHEN** người dùng mở một bảng dữ liệu trong lúc ngoại tuyến ở giai đoạn chưa hỗ trợ
- **THEN** hệ thống nêu rõ bảng dữ liệu chưa dùng được ngoại tuyến
