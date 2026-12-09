# Spec Delta

## Purpose

**Đợt:** Beta

Bổ sung khớp ngữ nghĩa và tín hiệu đồ thị liên kết vào tìm kiếm đã có từ đợt MVP, gộp ba
nguồn tín hiệu thành một bảng xếp hạng. Đây cũng là tầng truy xuất dùng chung cho hỏi đáp.
Tương ứng dòng "Tìm toàn văn tiếng Việt, không phân biệt dấu" của bảng tính năng và phần "vector, đồ thị: Beta" của bảng đối chiếu.

## ADDED Requirements

### Requirement: Kết hợp khớp từ khóa và khớp ngữ nghĩa

Hệ thống SHALL gộp kết quả của tìm theo từ khóa và tìm theo ngữ nghĩa thành một bảng xếp hạng
duy nhất, và SHALL trả kết quả cả khi truy vấn không trùng chữ nào với tài liệu.

#### Scenario: Truy vấn khác chữ nhưng cùng ý
- **WHEN** người dùng tìm "chi phí dự án" trong không gian có tài liệu nói về "ngân sách công trình"
- **THEN** tài liệu đó nằm trong kết quả

#### Scenario: Tìm mã lỗi hiếm
- **WHEN** người dùng tìm một chuỗi mã hiếm xuất hiện đúng một lần
- **THEN** tài liệu chứa chuỗi đó xếp đầu

### Requirement: Tín hiệu liên kết giữa các trang

Hệ thống SHALL dùng đồ thị liên kết giữa các trang làm một tín hiệu xếp hạng, tính theo ngữ cảnh
trang người dùng đang mở, và MUST chỉ tính trên các trang người dùng có quyền xem.

#### Scenario: Trang được nhiều trang liên quan trỏ tới
- **GIVEN** hai tài liệu khớp truy vấn ngang nhau
- **WHEN** một trong hai được nhiều trang gần ngữ cảnh đang mở trỏ tới
- **THEN** trang đó xếp trên

#### Scenario: Trang ngoài quyền không góp tín hiệu
- **GIVEN** một trang người dùng không được xem đang trỏ tới trang X
- **WHEN** người đó tìm kiếm
- **THEN** liên kết từ trang ngoài quyền không làm trang X được nâng hạng

### Requirement: Tầng truy xuất dùng chung với hỏi đáp

Hệ thống SHALL cung cấp cùng một tầng truy xuất cho tìm kiếm và cho hỏi đáp, sao cho hai tính
năng áp dụng cùng một luật phân quyền và cùng cách xếp hạng.

#### Scenario: Cùng truy vấn, cùng tập tài liệu
- **WHEN** cùng một truy vấn được chạy qua đường tìm kiếm và qua đường hỏi đáp của cùng người dùng
- **THEN** tập tài liệu được phép dùng là như nhau
