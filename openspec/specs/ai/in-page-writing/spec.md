# in-page-writing Specification

## Purpose

**Đợt:** MVP

Trợ lý viết, tóm tắt và dịch ngay trong trang đang soạn, trên phần người dùng chọn.
Tương ứng dòng "Viết, tóm tắt, dịch trong trang".

## Requirements

### Requirement: Viết, tóm tắt và dịch trên phần được chọn

Hệ thống SHALL cho người dùng chọn một phần nội dung trong trang và yêu cầu viết tiếp, tóm tắt
hoặc dịch phần đó.

#### Scenario: Tóm tắt một vùng chọn
- **WHEN** người dùng chọn ba đoạn văn và yêu cầu tóm tắt
- **THEN** hệ thống trả về bản tóm tắt của đúng ba đoạn đó

#### Scenario: Dịch giữ định dạng khối
- **WHEN** người dùng dịch một vùng chọn có danh sách và tiêu đề
- **THEN** bản dịch giữ nguyên cấu trúc danh sách và tiêu đề

### Requirement: Xem trước rồi mới ghi vào trang

Hệ thống MUST hiện kết quả cho người dùng xem trước, và MUST chỉ ghi vào trang sau khi người
dùng chấp nhận.

#### Scenario: Người dùng từ chối kết quả
- **WHEN** người dùng từ chối kết quả được đề xuất
- **THEN** nội dung trang không đổi

#### Scenario: Chèn kết quả
- **WHEN** người dùng chấp nhận kết quả
- **THEN** kết quả được chèn thành khối trong trang và việc chèn hoàn tác được như mọi sửa đổi khác

### Requirement: Che định danh trước khi gửi

Hệ thống MUST đưa nội dung được chọn qua lớp che định danh trước khi gửi tới mô hình, và SHALL
khôi phục định danh trong kết quả trước khi hiện cho người dùng.

#### Scenario: Vùng chọn chứa định danh
- **WHEN** vùng chọn chứa tên người và số điện thoại
- **THEN** văn bản rời hệ thống không chứa hai thứ đó, còn kết quả hiện ra vẫn đúng tên và số gốc

### Requirement: Chỉ làm việc trên nội dung người dùng có quyền xem

Hệ thống MUST chỉ gửi đi phần nội dung người dùng có quyền xem, và MUST không mở rộng ngữ cảnh
sang trang người đó không được xem.

#### Scenario: Trang có phần bị giới hạn
- **WHEN** người dùng yêu cầu tóm tắt trong một trang mà họ chỉ được xem một phần
- **THEN** chỉ phần được phép xem được gửi đi

### Requirement: Báo lỗi rõ khi mô hình không trả lời được

Hệ thống SHALL báo lỗi rõ ràng và giữ nguyên nội dung trang khi lần gọi mô hình thất bại hoặc
quá thời gian chờ.

#### Scenario: Mô hình quá thời gian chờ
- **WHEN** lần gọi mô hình vượt thời gian chờ đã định
- **THEN** người dùng nhận thông báo lỗi và nội dung trang không đổi
