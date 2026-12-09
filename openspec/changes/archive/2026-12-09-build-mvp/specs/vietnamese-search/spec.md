# Spec Delta

## Purpose

**Đợt:** MVP

Tìm toàn văn tiếng Việt trong không gian bằng khớp từ khóa, khớp cả khi người dùng gõ không
dấu và ưu tiên cụm âm tiết liền nhau. Tương ứng dòng "Tìm toàn văn tiếng Việt, không phân biệt dấu" của bảng tính năng và phần "BM25 + bigram âm tiết" của bảng đối chiếu.

## ADDED Requirements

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
