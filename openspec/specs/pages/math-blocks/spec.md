# math-blocks Specification

## Purpose

**Đợt:** MVP

Khối công thức toán viết bằng LaTeX, hiện thành ký hiệu toán học khi đọc. Tương ứng dòng
"Render công thức toán (LaTeX)", đối chiếu với Equation của OneNote.

## Requirements

### Requirement: Khối công thức LaTeX

Hệ thống SHALL hỗ trợ khối công thức nhận cú pháp LaTeX và hiện kết quả đã dựng hình khi
người dùng rời khỏi khối. Hệ thống SHALL lưu nguyên văn bản LaTeX chứ không lưu ảnh đã dựng.

#### Scenario: Dựng hình công thức hợp lệ
- **WHEN** người dùng nhập `\frac{a}{b}` vào một khối công thức rồi rời khỏi khối
- **THEN** khối hiện phân số a trên b và nguyên văn LaTeX vẫn được giữ trong dữ liệu trang

#### Scenario: Công thức sai cú pháp không làm vỡ trang
- **WHEN** người dùng nhập một chuỗi LaTeX sai cú pháp
- **THEN** khối hiện nguyên văn kèm báo lỗi ngay tại khối, các khối khác của trang vẫn hiện bình thường

### Requirement: Công thức trong dòng văn

Hệ thống SHALL cho phép chèn công thức ngắn vào giữa một đoạn văn, và MUST không chặn bộ gõ
tiếng Việt ở phần chữ còn lại của đoạn.

#### Scenario: Gõ tiếng Việt ngay sau công thức trong dòng
- **WHEN** người dùng chèn một công thức trong dòng rồi gõ tiếp "phương trình" bằng Telex
- **THEN** chữ tiếng Việt hiện đúng dấu và công thức giữ nguyên

### Requirement: Công thức giữ được khi xuất file

Hệ thống SHALL giữ công thức khi xuất trang ra PDF và Markdown, trong đó bản Markdown giữ
nguyên văn LaTeX.

#### Scenario: Xuất trang có công thức ra Markdown
- **WHEN** người dùng xuất một trang chứa khối công thức ra Markdown
- **THEN** file nhận được chứa đúng nguyên văn LaTeX của khối đó
