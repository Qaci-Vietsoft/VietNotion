# comments-mentions Specification

## Purpose

**Đợt:** MVP

Nhận xét neo vào đoạn văn cụ thể, nhắc tên người khác, và thông báo cho người được nhắc.
Tương ứng dòng "Nhận xét, nhắc tên (@), thông báo".

## Requirements

### Requirement: Nhận xét neo theo đoạn văn

Hệ thống SHALL neo mỗi nhận xét vào một đoạn văn bản cụ thể, và SHALL giữ nhận xét bám đúng
đoạn đó khi nội dung xung quanh thay đổi.

#### Scenario: Chèn chữ phía trên đoạn được nhận xét
- **WHEN** một người chèn hai đoạn văn mới phía trên đoạn đang có nhận xét
- **THEN** nhận xét vẫn neo đúng vào đoạn cũ, không trôi sang đoạn khác

#### Scenario: Đoạn được nhận xét bị xóa
- **WHEN** đoạn được neo nhận xét bị xóa
- **THEN** nhận xét được đánh dấu là mất chỗ neo, vẫn đọc được, và không gắn nhầm sang đoạn khác

### Requirement: Giải quyết nhận xét

Hệ thống SHALL cho đánh dấu một nhận xét là đã giải quyết và mở lại được, và SHALL không xóa
nội dung nhận xét khi giải quyết.

#### Scenario: Đánh dấu đã giải quyết
- **WHEN** người dùng đánh dấu một nhận xét là đã giải quyết
- **THEN** nhận xét ẩn khỏi danh sách đang mở nhưng vẫn xem lại được

### Requirement: Nhắc tên chỉ gợi ý người có quyền xem

Hệ thống MUST chỉ gợi ý những người có quyền xem trang khi người dùng nhắc tên, và MUST từ chối
nhắc tên người không có quyền xem trang đó.

#### Scenario: Gõ tên người không có quyền
- **WHEN** người dùng gõ tên một người không có quyền xem trang
- **THEN** người đó không xuất hiện trong danh sách gợi ý

#### Scenario: Nhắc tên gửi thẳng qua API
- **WHEN** một yêu cầu tạo nhận xét nhắc tên người không có quyền xem trang
- **THEN** hệ thống từ chối yêu cầu

### Requirement: Thông báo cho người được nhắc

Hệ thống SHALL gửi thông báo tới người được nhắc tên, kèm liên kết mở đúng trang và đúng nhận
xét, và MUST kiểm lại quyền xem tại thời điểm gửi.

#### Scenario: Người được nhắc mở thông báo
- **WHEN** người được nhắc mở thông báo
- **THEN** hệ thống mở đúng trang và cuộn tới đúng nhận xét

#### Scenario: Mất quyền trước khi thông báo được gửi
- **GIVEN** người được nhắc mất quyền xem trang sau khi nhận xét được tạo
- **WHEN** hệ thống chuẩn bị gửi thông báo
- **THEN** thông báo không được gửi

### Requirement: Không gửi trùng thông báo

Hệ thống MUST không gửi quá một thông báo cho cùng một người về cùng một sự kiện, kể cả khi
tiến trình gửi chạy lại.

#### Scenario: Tiến trình gửi chạy lại
- **WHEN** tiến trình gửi thông báo xử lý lại một sự kiện đã gửi
- **THEN** người nhận không nhận thêm thông báo thứ hai
