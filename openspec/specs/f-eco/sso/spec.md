# sso Specification

## Purpose

**Đợt:** MVP

Đăng nhập VietNotion bằng tài khoản F-Eco, không cần mật khẩu riêng.
Tương ứng dòng "Đăng nhập một lần bằng tài khoản F-Eco".

## Requirements

### Requirement: Đăng nhập bằng tài khoản F-Eco

Hệ thống SHALL cho người dùng đăng nhập bằng tài khoản F-Eco qua luồng ủy quyền chuẩn có chống
chặn mã, và MUST không bao giờ nhận hay lưu mật khẩu F-Eco của người dùng.

#### Scenario: Đăng nhập lần đầu
- **WHEN** người dùng chọn đăng nhập bằng F-Eco và ủy quyền thành công
- **THEN** người dùng vào được VietNotion và hệ thống không lưu mật khẩu nào của họ

#### Scenario: Người dùng từ chối ủy quyền
- **WHEN** người dùng từ chối ở màn hình ủy quyền của F-Eco
- **THEN** hệ thống đưa họ về màn hình đăng nhập kèm lý do, không tạo tài khoản

### Requirement: Tự tạo tài khoản ở lần đăng nhập đầu

Hệ thống SHALL tạo tài khoản VietNotion ở lần đăng nhập F-Eco đầu tiên, và SHALL gắn tài khoản
đó với định danh F-Eco bền vững chứ không với địa chỉ thư điện tử.

#### Scenario: Người dùng đổi địa chỉ thư ở F-Eco
- **GIVEN** một người đã đăng nhập trước đó
- **WHEN** họ đổi địa chỉ thư ở F-Eco rồi đăng nhập lại
- **THEN** họ vào đúng tài khoản cũ với đủ dữ liệu, không bị tạo tài khoản thứ hai

#### Scenario: Hai người trùng tên
- **WHEN** hai người có cùng tên hiển thị đăng nhập
- **THEN** hệ thống tạo hai tài khoản riêng theo hai định danh F-Eco khác nhau

### Requirement: Khóa tài khoản F-Eco thì mất phiên

Hệ thống MUST chấm dứt mọi phiên đang mở của một người trong vòng thời gian đã định khi tài
khoản F-Eco của người đó bị khóa, và MUST từ chối đăng nhập lại.

#### Scenario: Tài khoản bị khóa khi đang dùng
- **GIVEN** một người đang mở ứng dụng
- **WHEN** tài khoản F-Eco của họ bị khóa
- **THEN** phiên của họ bị chấm dứt và yêu cầu tiếp theo bị từ chối

#### Scenario: Thử đăng nhập lại sau khi bị khóa
- **WHEN** người có tài khoản bị khóa thử đăng nhập
- **THEN** hệ thống từ chối

### Requirement: Đăng xuất chấm dứt phiên ở phía VietNotion

Hệ thống SHALL chấm dứt phiên phía VietNotion khi người dùng đăng xuất, và MUST từ chối mọi yêu
cầu dùng lại phiên đã chấm dứt.

#### Scenario: Dùng lại phiên cũ
- **WHEN** một yêu cầu dùng phiên đã đăng xuất
- **THEN** hệ thống từ chối

### Requirement: Hỏng phía F-Eco không làm mất dữ liệu

Hệ thống SHALL báo lỗi rõ ràng và giữ nguyên dữ liệu khi không liên lạc được với F-Eco, và
SHALL cho người đang có phiên hợp lệ tiếp tục làm việc tới khi phiên hết hạn.

#### Scenario: F-Eco không phản hồi lúc đăng nhập
- **WHEN** F-Eco không phản hồi trong lúc người dùng đăng nhập
- **THEN** hệ thống nêu rõ đang không liên lạc được với F-Eco thay vì báo sai mật khẩu
