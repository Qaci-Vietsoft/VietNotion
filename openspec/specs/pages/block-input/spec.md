# block-input Specification

## Purpose

**Đợt:** MVP

Các cách nhập nhanh trong trình soạn thảo: lệnh gạch chéo, kéo thả khối, gõ và dán Markdown,
tất cả phải sống chung được với bộ gõ tiếng Việt. Tương ứng dòng "Lệnh gạch chéo (/), kéo thả
khối, Markdown".

## Requirements

### Requirement: Lệnh gạch chéo tìm được khi gõ không dấu

Hệ thống SHALL mở danh sách lệnh khi người dùng gõ dấu gạch chéo ở đầu khối trống, SHALL lọc
danh sách theo chữ gõ tiếp, và SHALL khớp cả khi người dùng gõ không dấu.

#### Scenario: Gõ không dấu vẫn ra lệnh có dấu
- **WHEN** người dùng gõ `/tieu` trong một khối trống
- **THEN** lệnh "Tiêu đề" xuất hiện trong danh sách

#### Scenario: Chọn bằng bàn phím
- **WHEN** người dùng dùng phím mũi tên rồi nhấn Enter trên một lệnh
- **THEN** khối hiện tại đổi sang kiểu tương ứng và con trỏ nằm trong khối đó

#### Scenario: Không có lệnh nào khớp
- **WHEN** chữ người dùng gõ sau dấu gạch chéo không khớp lệnh nào
- **THEN** danh sách đóng lại và chữ vừa gõ được giữ nguyên như văn bản thường

### Requirement: Không làm vỡ bộ gõ Telex và VNI

Hệ thống SHALL không xử lý phím tắt, không đổi kiểu khối và không vẽ lại khối đang soạn khi bộ
gõ đang trong quá trình ghép chữ.

#### Scenario: Gõ tiếng Việt có dấu
- **WHEN** người dùng gõ "Tieengs Vieetj" bằng Telex trong một khối
- **THEN** kết quả trong khối là "Tiếng Việt" và không ký tự nào bị mất hay đảo chỗ

#### Scenario: Phím Enter trong lúc ghép chữ
- **WHEN** bộ gõ đang mở bảng chọn chữ và người dùng nhấn Enter để chọn
- **THEN** Enter thuộc về bộ gõ, hệ thống không tạo khối mới

### Requirement: Kéo thả khối

Hệ thống SHALL cho phép kéo một khối tới vị trí khác trong cùng trang bằng tay nắm của khối, và
SHALL hiện trước vị trí khối sẽ rơi vào.

#### Scenario: Kéo khối xuống dưới
- **WHEN** người dùng kéo khối thứ nhất xuống giữa khối thứ ba và thứ tư
- **THEN** khối nằm đúng vị trí mới và thứ tự các khối còn lại giữ nguyên

#### Scenario: Thả ra ngoài vùng hợp lệ
- **WHEN** người dùng thả khối ra ngoài vùng tài liệu
- **THEN** khối trở về vị trí cũ và tài liệu không đổi

### Requirement: Gõ tắt Markdown

Hệ thống SHALL chuyển các ký hiệu Markdown mở đầu khối thành kiểu khối tương ứng ngay khi gõ.

#### Scenario: Gõ ký hiệu tiêu đề
- **WHEN** người dùng gõ `# ` ở đầu một khối trống
- **THEN** khối thành tiêu đề và ký hiệu `# ` không còn trong nội dung

#### Scenario: Ký hiệu nằm giữa dòng
- **WHEN** người dùng gõ `- ` ở giữa một câu đang viết
- **THEN** ký tự được giữ nguyên là văn bản thường, khối không đổi kiểu

### Requirement: Dán Markdown thành nhiều khối

Hệ thống SHALL chuyển văn bản Markdown nhiều dòng được dán vào thành đúng các khối tương ứng,
giữ nguyên thứ tự.

#### Scenario: Dán tài liệu Markdown
- **WHEN** người dùng dán một đoạn Markdown gồm tiêu đề, danh sách và bảng
- **THEN** nội dung thành các khối tiêu đề, danh sách và bảng đúng thứ tự như trong văn bản dán

#### Scenario: Dán một dòng chữ thường
- **WHEN** người dùng dán một dòng chữ không chứa ký hiệu Markdown vào giữa một khối đang có chữ
- **THEN** chữ được chèn vào trong khối hiện tại, không tạo khối mới
