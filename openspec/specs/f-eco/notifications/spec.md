# notifications Specification

## Purpose

**Đợt:** MVP

Đẩy thông báo của VietNotion vào trung tâm thông báo chung của F-Eco, để người dùng xem một chỗ.
Tương ứng dòng "Thông báo qua trung tâm thông báo F-Eco".

## Requirements

### Requirement: Đẩy thông báo sang trung tâm thông báo F-Eco

Hệ thống SHALL gửi các thông báo dành cho người dùng sang trung tâm thông báo F-Eco.

#### Scenario: Người dùng được nhắc tên
- **WHEN** một người được nhắc tên trong nhận xét
- **THEN** thông báo tương ứng xuất hiện trong trung tâm thông báo F-Eco của người đó

### Requirement: Bấm thông báo mở đúng chỗ

Hệ thống SHALL kèm theo mỗi thông báo một liên kết mở đúng trang, và đúng nhận xét khi thông
báo nói về nhận xét.

#### Scenario: Mở thông báo về nhận xét
- **WHEN** người dùng bấm vào thông báo về một nhận xét
- **THEN** VietNotion mở đúng trang và cuộn tới đúng nhận xét đó

#### Scenario: Nội dung đích đã bị xóa
- **WHEN** người dùng bấm vào thông báo mà trang đích đã bị xóa
- **THEN** hệ thống nêu rõ nội dung không còn, thay vì hiện trang lỗi

### Requirement: Không gửi trùng

Hệ thống MUST không đẩy quá một thông báo cho cùng một người về cùng một sự kiện, kể cả khi
tiến trình gửi chạy lại hoặc lần gửi trước hết thời gian chờ.

#### Scenario: Gửi lại sau khi hết thời gian chờ
- **WHEN** lần gửi đầu hết thời gian chờ nhưng thực ra đã tới nơi, và hệ thống gửi lại
- **THEN** người dùng chỉ thấy một thông báo

### Requirement: Người dùng tắt được theo loại

Hệ thống SHALL cho người dùng tắt từng loại thông báo, và MUST không gửi loại đã bị tắt.

#### Scenario: Tắt một loại
- **WHEN** người dùng tắt loại thông báo về nhận xét
- **THEN** các sự kiện nhận xét sau đó không sinh ra thông báo cho người đó, còn loại khác vẫn gửi

### Requirement: Chỉ thông báo cho người có quyền xem

Hệ thống MUST kiểm quyền xem tại thời điểm gửi, và MUST không để tiêu đề trang hay trích đoạn
nội dung lọt vào thông báo của người không có quyền xem.

#### Scenario: Mất quyền trước khi thông báo được đẩy
- **GIVEN** người nhận đã mất quyền xem trang sau khi sự kiện xảy ra
- **WHEN** hệ thống chuẩn bị đẩy thông báo
- **THEN** thông báo không được gửi

### Requirement: F-Eco hỏng không làm mất thông báo

Hệ thống SHALL giữ lại thông báo chưa gửi được và SHALL gửi lại khi trung tâm thông báo F-Eco
hoạt động trở lại.

#### Scenario: Trung tâm thông báo tạm ngừng
- **WHEN** trung tâm thông báo F-Eco không nhận trong một giờ rồi hoạt động lại
- **THEN** các thông báo trong khoảng đó được gửi, mỗi cái đúng một lần
