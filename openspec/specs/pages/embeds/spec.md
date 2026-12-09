# embeds Specification

## Purpose

**Đợt:** MVP

Nhúng nội dung từ địa chỉ web ngoài vào trang: lấy tiêu đề và ảnh xem trước, và nhúng khung
tương tác cho các nguồn được cho phép. Tương ứng dòng "Nhúng nội dung ngoài".

## Requirements

### Requirement: Lấy thông tin xem trước của liên kết ngoài

Hệ thống SHALL lấy tiêu đề và ảnh xem trước của một địa chỉ web từ siêu dữ liệu công khai của
trang đó, và SHALL hiện địa chỉ trần khi không lấy được.

#### Scenario: Liên kết có siêu dữ liệu
- **WHEN** người dùng dán một địa chỉ web có siêu dữ liệu xem trước
- **THEN** khối nhúng hiện tiêu đề và ảnh xem trước của trang đó

#### Scenario: Máy chủ đích không trả lời
- **WHEN** máy chủ đích không trả lời trong thời gian chờ đã định
- **THEN** khối hiện địa chỉ trần, nêu rằng chưa lấy được xem trước, và không chặn thao tác soạn thảo

### Requirement: Chặn truy cập mạng nội bộ khi lấy xem trước

Hệ thống MUST từ chối lấy nội dung từ địa chỉ trỏ vào mạng nội bộ, máy cục bộ hoặc dịch vụ siêu
dữ liệu của nhà cung cấp hạ tầng, kể cả khi địa chỉ chuyển hướng tới đó.

#### Scenario: Địa chỉ trỏ thẳng vào mạng nội bộ
- **WHEN** người dùng dán một địa chỉ trỏ tới dải địa chỉ nội bộ
- **THEN** hệ thống từ chối lấy nội dung và không gửi yêu cầu nào tới địa chỉ đó

#### Scenario: Chuyển hướng vào mạng nội bộ
- **GIVEN** một địa chỉ công khai chuyển hướng sang địa chỉ mạng nội bộ
- **WHEN** hệ thống đi theo chuyển hướng
- **THEN** hệ thống dừng tại bước chuyển hướng đó và không lấy nội dung

#### Scenario: Tên miền phân giải ra địa chỉ nội bộ
- **GIVEN** một tên miền công khai phân giải ra địa chỉ thuộc dải nội bộ
- **WHEN** hệ thống chuẩn bị gửi yêu cầu
- **THEN** hệ thống từ chối trước khi gửi

### Requirement: Chỉ nhúng khung tương tác cho nguồn được cho phép

Hệ thống SHALL chỉ nhúng khung tương tác cho các nguồn nằm trong danh sách cho phép, SHALL chạy
khung đó trong chế độ hạn chế quyền, và SHALL hiện liên kết thường cho mọi nguồn khác.

#### Scenario: Nguồn nằm trong danh sách cho phép
- **WHEN** người dùng nhúng một địa chỉ thuộc nguồn được cho phép
- **THEN** nội dung hiện trong khung hạn chế quyền, không chạm được vào phiên đăng nhập của người xem

#### Scenario: Nguồn ngoài danh sách
- **WHEN** người dùng nhúng một địa chỉ không thuộc danh sách cho phép
- **THEN** hệ thống hiện liên kết kèm xem trước thay vì khung tương tác
