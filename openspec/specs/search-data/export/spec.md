# export Specification

## Purpose

**Đợt:** MVP

Xuất trang ra PDF, Markdown và HTML, chỉ gồm nội dung người xuất có quyền xem.
Tương ứng dòng "Xuất PDF, Markdown, HTML".

## Requirements

### Requirement: Xuất ba định dạng từ cấu trúc khối

Hệ thống SHALL xuất một trang hoặc một cây trang ra PDF, Markdown và HTML, giữ đúng thứ tự khối
và cấu trúc trang lồng nhau.

#### Scenario: Xuất cây trang ra Markdown
- **WHEN** người dùng xuất một cây trang ra Markdown
- **THEN** tệp kết quả chứa nội dung mọi trang trong cây theo đúng thứ tự và cấp

#### Scenario: Xuất khối bảng và ảnh
- **WHEN** trang có khối bảng và khối ảnh
- **THEN** bản xuất giữ được bảng và ảnh ở cả ba định dạng

### Requirement: Chỉ xuất nội dung người xuất có quyền xem

Hệ thống MUST loại khỏi bản xuất mọi trang và nội dung mà người thực hiện không có quyền xem, và
MUST nêu số phần bị loại.

#### Scenario: Cây có trang bị giới hạn
- **GIVEN** trong cây có một trang người xuất không được xem
- **WHEN** người đó xuất cả cây
- **THEN** trang đó không nằm trong tệp kết quả, kể cả tiêu đề, và báo cáo nêu đã loại bao nhiêu trang

### Requirement: PDF hiện đúng tiếng Việt

Hệ thống MUST nhúng phông chữ hỗ trợ đầy đủ dấu tiếng Việt vào PDF, sao cho chữ có dấu không bị
mất dấu hay thành ô vuông trên máy không cài phông đó.

#### Scenario: Mở PDF trên máy khác
- **WHEN** bản PDF chứa chữ "Nguyễn Thị Hoà" được mở trên máy không cài phông tiếng Việt
- **THEN** chữ hiện đúng đủ dấu

### Requirement: Liên kết trang trong bản xuất

Hệ thống SHALL chuyển liên kết tới trang nằm trong cùng bản xuất thành liên kết nội bộ của tệp,
và SHALL giữ liên kết tới trang ngoài bản xuất ở dạng chữ không dẫn ra ngoài.

#### Scenario: Liên kết tới trang cùng bản xuất
- **WHEN** trang A và trang B cùng được xuất và A trỏ tới B
- **THEN** liên kết trong tệp dẫn tới phần nội dung của B trong chính tệp đó
