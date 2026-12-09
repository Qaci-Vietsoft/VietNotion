# vietnamese-search Specification

## Purpose

**Đợt:** MVP cho khớp từ khóa; Beta cho khớp ngữ nghĩa và tín hiệu đồ thị liên kết

Tìm toàn văn tiếng Việt trong không gian, khớp cả khi người dùng gõ không dấu, ưu tiên cụm âm
tiết liền nhau, rồi gộp thêm khớp ngữ nghĩa và tín hiệu liên kết giữa các trang. Đây cũng là
tầng truy xuất dùng chung cho hỏi đáp. Tương ứng dòng "Tìm toàn văn tiếng Việt, không phân biệt
dấu" của bảng tính năng.

## Requirements

### Requirement: Tìm được khi gõ không dấu

Hệ thống SHALL trả về tài liệu có dấu khi người dùng gõ truy vấn không dấu, và SHALL xếp tài
liệu khớp đúng dấu lên trước khi truy vấn có dấu.

#### Scenario: Truy vấn không dấu
- **WHEN** người dùng tìm "ha noi"
- **THEN** tài liệu chứa "Hà Nội" nằm trong kết quả

#### Scenario: Truy vấn có dấu được ưu tiên đúng dấu
- **GIVEN** có tài liệu chứa "Hà Nội" và tài liệu chứa "Ha Noi"
- **WHEN** người dùng tìm "Hà Nội"
- **THEN** tài liệu chứa "Hà Nội" xếp trên tài liệu chứa "Ha Noi"

#### Scenario: Chữ đ không dấu
- **WHEN** người dùng tìm "da nang"
- **THEN** tài liệu chứa "Đà Nẵng" nằm trong kết quả

### Requirement: Khớp cụm từ nhiều âm tiết

Tiếng Việt viết rời từng âm tiết nên hệ thống SHALL xếp tài liệu chứa đủ cụm âm tiết liền nhau
lên trên tài liệu chỉ chứa các âm tiết đó nằm rải rác.

#### Scenario: Cụm liền nhau xếp trên cụm rải rác
- **GIVEN** tài liệu A chứa "học máy" và tài liệu B chứa "học" và "máy" ở hai đoạn cách xa nhau
- **WHEN** người dùng tìm "học máy"
- **THEN** tài liệu A xếp trên tài liệu B

#### Scenario: Cụm ba âm tiết
- **WHEN** người dùng tìm "trí tuệ nhân tạo"
- **THEN** tài liệu chứa đúng cụm bốn âm tiết liền nhau xếp trên tài liệu chỉ chứa "nhân tạo"

### Requirement: Kết quả tìm kiếm chịu phân quyền

Hệ thống MUST lọc theo quyền xem trước khi trả kết quả, và MUST không để lộ tiêu đề, đoạn trích
hay sự tồn tại của tài liệu người dùng không được xem.

#### Scenario: Tài liệu ngoài quyền khớp truy vấn
- **GIVEN** một tài liệu khớp truy vấn nhưng người dùng không có quyền xem
- **WHEN** người dùng tìm kiếm
- **THEN** tài liệu đó không xuất hiện, kể cả trong số đếm kết quả

#### Scenario: Thu hồi quyền rồi tìm lại
- **WHEN** quyền xem một trang bị thu hồi và người dùng tìm lại đúng truy vấn cũ
- **THEN** trang đó không còn trong kết quả

### Requirement: Nội dung mới tìm được trong thời gian đã định

Hệ thống SHALL đưa nội dung vừa sửa vào kết quả tìm kiếm trong vòng 60 giây, và SHALL không
chặn thao tác soạn thảo trong lúc cập nhật chỉ mục.

#### Scenario: Vừa gõ xong đã tìm được
- **WHEN** người dùng gõ một từ hiếm vào trang rồi tìm từ đó sau một phút
- **THEN** trang vừa sửa nằm trong kết quả

#### Scenario: Trang bị xóa
- **WHEN** một trang được đưa vào thùng rác
- **THEN** trang đó không còn trong kết quả tìm kiếm thông thường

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
