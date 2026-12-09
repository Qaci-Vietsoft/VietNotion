# mcp-gateway Specification

## Purpose

**Đợt:** Beta

Cổng MCP để tác tử AI bên ngoài đọc và ghi dữ liệu VietNotion theo một giao thức chuẩn, dưới
quyền của người đã cấp phép. Tương ứng phần "cổng MCP" của dòng Developer.

## Requirements

### Requirement: Cổng MCP công bố công cụ đọc và ghi

Hệ thống SHALL cung cấp một cổng MCP công bố các công cụ tìm trang, đọc trang, tạo trang và sửa
trang, kèm mô tả tham số của từng công cụ.

#### Scenario: Tác tử hỏi danh sách công cụ
- **WHEN** một tác tử đã cấp phép hỏi danh sách công cụ của cổng
- **THEN** cổng trả về các công cụ tìm, đọc, tạo và sửa trang kèm mô tả tham số

### Requirement: Mọi lời gọi chạy dưới quyền của người cấp phép

Cổng MCP MUST dùng chung hàm kiểm quyền với API, và MUST không cho tác tử đọc hay ghi vượt
quá quyền của người đã cấp phép.

#### Scenario: Tác tử xin trang ngoài quyền
- **WHEN** tác tử gọi công cụ đọc trang trên một trang mà người cấp phép không có quyền xem
- **THEN** cổng từ chối và không trả về nội dung trang

#### Scenario: Thu hồi cấp phép
- **WHEN** người dùng thu hồi cấp phép của một tác tử
- **THEN** lời gọi tiếp theo của tác tử bị từ chối

### Requirement: Giới hạn nhịp gọi và ghi nhật ký

Hệ thống SHALL giới hạn số lời gọi mỗi phút cho từng cấp phép, và SHALL ghi nhật ký mọi lời gọi
có ghi dữ liệu kèm tên tác tử, thời điểm và trang bị tác động.

#### Scenario: Vượt giới hạn nhịp gọi
- **WHEN** một tác tử gọi vượt quá giới hạn mỗi phút
- **THEN** cổng trả lỗi vượt giới hạn và nêu thời điểm được gọi lại

#### Scenario: Soát lại việc tác tử đã sửa
- **WHEN** quản trị viên mở nhật ký của một tác tử
- **THEN** nhật ký liệt kê từng lần ghi kèm thời điểm và trang bị tác động
