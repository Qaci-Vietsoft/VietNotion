# web-clipper Specification

## Purpose

**Đợt:** GA

Lưu một trang web đang mở trong VietBrowser thành trang VietNotion. Tương ứng dòng "Lưu trang
web từ VietBrowser vào VietNotion", đối chiếu với OneNote Web Clipper.

## Requirements

### Requirement: Lưu trang web thành trang VietNotion

Hệ thống SHALL nhận yêu cầu lưu từ VietBrowser kèm địa chỉ và nội dung trang web, và SHALL tạo
một trang mới ở vị trí người dùng chọn, giữ tiêu đề, phần chữ chính và địa chỉ gốc.

#### Scenario: Lưu một bài viết
- **WHEN** người dùng bấm lưu một bài viết trong VietBrowser và chọn trang cha
- **THEN** một trang mới được tạo dưới trang cha đó, có tiêu đề bài viết, phần chữ chính và liên kết về địa chỉ gốc

#### Scenario: Lưu phần đang bôi đen
- **WHEN** người dùng bôi đen một đoạn rồi bấm lưu
- **THEN** trang mới chỉ chứa đoạn đã bôi đen kèm địa chỉ gốc

### Requirement: Ảnh trong trang web được lưu lại

Hệ thống SHALL tải ảnh của trang web về kho tệp của không gian, để trang đã lưu vẫn xem được
khi địa chỉ gốc không còn.

#### Scenario: Địa chỉ gốc chết
- **WHEN** trang web gốc bị gỡ và người dùng mở trang đã lưu
- **THEN** chữ và ảnh vẫn hiện đầy đủ từ kho tệp của không gian

### Requirement: Nội dung lưu về không được tin cậy

Hệ thống MUST lọc bỏ mã kịch bản và khung nhúng khỏi nội dung lấy từ trang web trước khi lưu.

#### Scenario: Trang web chứa mã kịch bản
- **WHEN** trang web gốc chứa thẻ kịch bản
- **THEN** trang đã lưu không chứa thẻ đó và không chạy mã nào khi mở
