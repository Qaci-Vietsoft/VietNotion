# import Specification

## Purpose

**Đợt:** MVP

Nhập nội dung từ Notion, Word, Markdown và CSV vào không gian, chạy ở tiến trình nền và báo rõ
phần không chuyển được. Tương ứng dòng "Nhập từ Notion, Word, Markdown, CSV".

## Requirements

### Requirement: Nhập chạy ở tiến trình nền

Hệ thống SHALL xử lý việc nhập ở tiến trình nền, SHALL cho người dùng theo dõi tiến độ, và MUST
không khóa giao diện trong lúc nhập.

#### Scenario: Nhập tệp lớn
- **WHEN** người dùng nhập một tệp chứa 500 trang
- **THEN** người dùng tiếp tục dùng được ứng dụng và xem được tiến độ nhập

#### Scenario: Đóng trình duyệt giữa chừng
- **WHEN** người dùng đóng trình duyệt trong lúc đang nhập
- **THEN** việc nhập vẫn chạy tiếp và kết quả có đủ khi người dùng quay lại

### Requirement: Chuyển tệp về cấu trúc khối

Hệ thống SHALL chuyển nội dung nhập vào thành các khối tương ứng, giữ cấu trúc trang lồng nhau
của nguồn khi nguồn có cấu trúc đó.

#### Scenario: Nhập Notion có trang lồng nhau
- **WHEN** người dùng nhập một bản xuất của Notion có trang lồng ba cấp
- **THEN** cấu trúc ba cấp được giữ nguyên trong cây trang mới

#### Scenario: Nhập Word có tiêu đề và bảng
- **WHEN** người dùng nhập một tệp Word có tiêu đề, danh sách và bảng
- **THEN** nội dung thành các khối tiêu đề, danh sách và bảng tương ứng

### Requirement: Đoán kiểu cột CSV cho người dùng sửa trước

Hệ thống SHALL đoán kiểu từng cột của tệp CSV, SHALL hiện bản xem trước cho người dùng sửa lại
kiểu, và SHALL chỉ nhập sau khi người dùng xác nhận.

#### Scenario: Cột bị đoán sai kiểu
- **WHEN** hệ thống đoán một cột số điện thoại là cột số
- **THEN** người dùng đổi được kiểu cột đó sang chữ trước khi nhập, và số 0 ở đầu không bị mất

#### Scenario: Xác nhận rồi mới ghi
- **WHEN** người dùng hủy ở bước xem trước
- **THEN** không hàng nào được tạo

### Requirement: Kiểm tệp nén độc hại

Hệ thống MUST từ chối tệp nén có đường dẫn thoát ra ngoài thư mục giải nén, có liên kết tượng
trưng, hoặc giãn nở vượt giới hạn đã định.

#### Scenario: Đường dẫn thoát thư mục
- **WHEN** người dùng nhập một tệp nén chứa mục có đường dẫn trỏ ra ngoài thư mục đích
- **THEN** hệ thống từ chối cả tệp và không ghi gì ra đĩa

#### Scenario: Tệp nén giãn nở quá lớn
- **WHEN** tệp nén giải nén ra vượt giới hạn kích thước đã định
- **THEN** hệ thống dừng giải nén và báo lỗi

### Requirement: Báo phần không chuyển được

Hệ thống SHALL nhập phần chuyển được và SHALL liệt kê phần không chuyển được kèm lý do và vị
trí trong nguồn, thay vì bỏ cả lần nhập.

#### Scenario: Tệp có phần không hỗ trợ
- **WHEN** tệp nhập chứa một loại nội dung hệ thống chưa hỗ trợ
- **THEN** phần còn lại vẫn được nhập và báo cáo nêu rõ mục nào bị bỏ qua và vì sao
