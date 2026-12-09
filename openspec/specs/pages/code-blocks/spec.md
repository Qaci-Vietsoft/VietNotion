# code-blocks Specification

## Purpose

**Đợt:** MVP

Khối mã nguồn có tô màu cú pháp theo ngôn ngữ. Tương ứng dòng "Code block có tô màu cú pháp";
cả OneNote lẫn Google Docs đều không có sẵn tính năng này.

## Requirements

### Requirement: Chọn ngôn ngữ cho khối mã

Hệ thống SHALL cho phép đặt ngôn ngữ của từng khối mã và SHALL tô màu cú pháp theo ngôn ngữ đó.
Khi không nhận ra ngôn ngữ, hệ thống SHALL hiện mã dạng chữ thuần thay vì báo lỗi.

#### Scenario: Tô màu theo ngôn ngữ đã chọn
- **WHEN** người dùng đặt ngôn ngữ của một khối mã là Rust
- **THEN** từ khóa, chuỗi và chú thích trong khối được tô khác màu nhau

#### Scenario: Ngôn ngữ lạ vẫn hiện được mã
- **WHEN** người dùng đặt một ngôn ngữ hệ thống không hỗ trợ
- **THEN** khối hiện mã dạng chữ thuần, giữ nguyên xuống dòng và khoảng trắng

### Requirement: Khối mã giữ nguyên văn bản

Hệ thống MUST không tự sửa nội dung khối mã: không tự viết hoa, không đổi dấu nháy, và MUST
tắt phím tắt Markdown bên trong khối mã.

#### Scenario: Gõ dấu sao trong khối mã
- **WHEN** người dùng gõ `**text**` bên trong một khối mã
- **THEN** nội dung giữ nguyên dấu sao, không bị đổi thành chữ in đậm

### Requirement: Sao chép mã

Hệ thống SHALL cung cấp cách sao chép toàn bộ nội dung một khối mã trong một thao tác.

#### Scenario: Sao chép cả khối
- **WHEN** người dùng bấm nút sao chép trên một khối mã dài 40 dòng
- **THEN** cả 40 dòng được đưa vào bộ nhớ tạm, giữ nguyên thụt đầu dòng
