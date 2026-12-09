# image-text Specification

## Purpose

**Đợt:** GA

Đọc chữ trong ảnh đã tải lên để tìm kiếm thấy được nội dung đó. Tương ứng phần "tìm chữ trong
ảnh: GA" của dòng Search, đối chiếu với khả năng tìm chữ trong ảnh của OneNote.

## Requirements

### Requirement: Đọc chữ tiếng Việt trong ảnh

Hệ thống SHALL đọc chữ từ ảnh được tải lên, giữ dấu tiếng Việt, và chạy việc này ở tiến trình
nền sau khi ảnh đã lưu xong.

#### Scenario: Ảnh chụp trang vở có dấu
- **WHEN** người dùng tải lên ảnh chụp một trang chữ viết in tiếng Việt có dấu
- **THEN** chữ đọc được lưu kèm ảnh và giữ đúng dấu

#### Scenario: Ảnh không có chữ
- **WHEN** ảnh tải lên không chứa chữ nào
- **THEN** hệ thống lưu kết quả rỗng và không báo lỗi cho người dùng

### Requirement: Chữ trong ảnh tìm được

Chữ đọc từ ảnh SHALL vào chỉ mục tìm kiếm của không gian và SHALL khớp được cả khi người dùng
gõ không dấu.

#### Scenario: Tìm không dấu ra ảnh
- **WHEN** người dùng tìm "bien ban hop" và một ảnh trong không gian chứa chữ "Biên bản họp"
- **THEN** trang chứa ảnh đó nằm trong kết quả, kèm chỉ dấu rằng khớp nằm trong ảnh

### Requirement: Quyền xem áp dụng cho chữ trong ảnh

Kết quả tìm kiếm khớp trong ảnh MUST đi qua cùng một hàm kiểm quyền với nội dung chữ thường.

#### Scenario: Người không có quyền không thấy ảnh
- **WHEN** người dùng không có quyền xem trang chứa ảnh thực hiện tìm kiếm khớp với chữ trong ảnh đó
- **THEN** kết quả không chứa trang đó và không lộ đoạn chữ trích ra từ ảnh
