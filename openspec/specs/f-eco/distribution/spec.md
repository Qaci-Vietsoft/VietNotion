# distribution Specification

## Purpose

**Đợt:** MVP

Phát hành VietNotion qua F-Launcher và giữ bản web cùng bản di động đi cùng một phiên bản.
Tương ứng dòng "Cài, cập nhật qua F-Launcher; bản web và di động".

## Requirements

### Requirement: Khai báo phiên bản theo chuẩn F-Launcher

Hệ thống SHALL công bố thông tin phiên bản theo đúng định dạng F-Launcher yêu cầu, để
F-Launcher cài và cập nhật được mà không cần thao tác tay.

#### Scenario: F-Launcher đọc bản phát hành mới
- **WHEN** một bản mới được phát hành
- **THEN** F-Launcher nhận ra có bản mới và cập nhật được cho người dùng

### Requirement: Bản web và bản di động dùng chung một lõi

Hệ thống SHALL xây bản di động từ cùng mã nguồn với bản web, sao cho một tính năng làm một lần
là có ở cả hai.

#### Scenario: Tính năng mới
- **WHEN** một tính năng được thêm vào bản web
- **THEN** tính năng đó cũng có trong bản di động của cùng phiên bản, không cần viết lại

### Requirement: Người dùng biết mình đang chạy phiên bản nào

Hệ thống SHALL hiện số phiên bản đang chạy ở chỗ người dùng xem được, để đối chiếu khi báo lỗi.

#### Scenario: Người dùng xem phiên bản
- **WHEN** người dùng mở phần thông tin ứng dụng
- **THEN** số phiên bản đang chạy hiện ra

### Requirement: Bản cũ không làm hỏng dữ liệu

Hệ thống MUST từ chối làm việc với dữ liệu do bản mới hơn tạo ra khi người dùng đang chạy bản
cũ, và SHALL yêu cầu cập nhật thay vì ghi đè.

#### Scenario: Bản cũ gặp dữ liệu bản mới
- **WHEN** một bản cũ gặp dữ liệu có định dạng của bản mới hơn
- **THEN** hệ thống yêu cầu cập nhật và không ghi gì lên dữ liệu đó
