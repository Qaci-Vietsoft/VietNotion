# public-api Specification

## Purpose

**Đợt:** Beta

API cho hệ thống ngoài đọc và ghi dữ liệu, và webhook báo sự kiện ra ngoài.
Tương ứng dòng "API và webhook".

## Requirements

### Requirement: API có tài liệu máy đọc được

Hệ thống SHALL công bố tài liệu API dạng máy đọc được mô tả mọi đường dẫn, tham số và mã lỗi, và
SHALL giữ tài liệu đó khớp với hành vi thật.

#### Scenario: Sinh mã khách từ tài liệu
- **WHEN** một lập trình viên sinh mã khách từ tài liệu API
- **THEN** mã sinh ra gọi được mọi đường dẫn được công bố mà không cần sửa tay

### Requirement: Token giới hạn theo quyền

Hệ thống MUST gắn mỗi token với quyền của một người dùng cụ thể và một phạm vi thao tác, và MUST
không cho token làm việc vượt quá quyền đó.

#### Scenario: Token chỉ đọc gọi lệnh ghi
- **WHEN** một token chỉ có phạm vi đọc gọi lệnh ghi
- **THEN** hệ thống từ chối

#### Scenario: Chủ token mất quyền
- **GIVEN** token thuộc về một người vừa bị gỡ khỏi không gian
- **WHEN** token được dùng để đọc một trang trong không gian đó
- **THEN** hệ thống từ chối

### Requirement: Thu hồi token

Hệ thống SHALL cho thu hồi token, và MUST từ chối mọi lần gọi bằng token đã thu hồi kể từ thời
điểm thu hồi.

#### Scenario: Gọi bằng token vừa thu hồi
- **WHEN** một token bị thu hồi rồi được dùng để gọi API
- **THEN** hệ thống từ chối

### Requirement: Giới hạn số lượt gọi

Hệ thống SHALL giới hạn số lượt gọi của mỗi token, và SHALL cho bên gọi biết hạn mức còn lại và
thời điểm được gọi lại.

#### Scenario: Vượt hạn mức
- **WHEN** một token vượt hạn mức số lượt gọi
- **THEN** hệ thống từ chối lần gọi tiếp theo và cho biết khi nào được gọi lại

### Requirement: Webhook có chữ ký xác thực

Hệ thống MUST ký mỗi lần gửi webhook bằng bí mật dùng chung với bên nhận, và SHALL kèm dấu thời
gian để bên nhận chống việc phát lại.

#### Scenario: Bên nhận kiểm chữ ký
- **WHEN** bên nhận kiểm chữ ký của một lần gửi hợp lệ
- **THEN** chữ ký khớp với nội dung nhận được

#### Scenario: Nội dung bị sửa trên đường
- **WHEN** nội dung bị sửa sau khi ký
- **THEN** chữ ký không khớp và bên nhận từ chối được

### Requirement: Gửi lại webhook khi lỗi

Hệ thống SHALL gửi lại webhook thất bại với khoảng cách giãn dần tới số lần tối đa đã định, và
SHALL cho người quản trị xem lịch sử gửi.

#### Scenario: Bên nhận tạm thời không phản hồi
- **WHEN** bên nhận trả lỗi ở lần gửi đầu rồi nhận được ở lần sau
- **THEN** sự kiện được tính là đã gửi và lịch sử ghi đủ số lần đã thử

#### Scenario: Bên nhận hỏng lâu
- **WHEN** bên nhận thất bại hết số lần tối đa
- **THEN** hệ thống dừng gửi sự kiện đó và ghi lý do vào lịch sử
