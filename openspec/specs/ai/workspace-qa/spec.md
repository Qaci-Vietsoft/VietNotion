# workspace-qa Specification

## Purpose

**Đợt:** Beta

Hỏi đáp bằng tiếng Việt trên toàn bộ tài liệu của không gian, trả lời kèm trích dẫn nguồn.
Tương ứng dòng "Hỏi đáp trên toàn bộ tài liệu của không gian".

## Requirements

### Requirement: Trả lời dựa trên tài liệu của không gian

Hệ thống SHALL trả lời câu hỏi dựa trên nội dung tài liệu trong không gian, dùng chung tầng
truy xuất với tìm kiếm.

#### Scenario: Câu hỏi có đáp án trong tài liệu
- **WHEN** người dùng hỏi một câu mà câu trả lời nằm trong một trang của không gian
- **THEN** hệ thống trả lời đúng nội dung trang đó

#### Scenario: Không có tài liệu nào trả lời được
- **WHEN** không tài liệu nào chứa câu trả lời
- **THEN** hệ thống nói rõ là không tìm thấy, thay vì bịa ra câu trả lời

### Requirement: Lọc quyền trước khi lấy ngữ cảnh

Hệ thống MUST áp quyền xem của người hỏi trước bước lấy ngữ cảnh, và MUST không dùng nội dung
người đó không được xem để tạo câu trả lời.

#### Scenario: Đáp án chỉ nằm trong trang bị giới hạn
- **GIVEN** câu trả lời chỉ có trong một trang người hỏi không được xem
- **WHEN** người đó đặt câu hỏi
- **THEN** hệ thống trả lời là không tìm thấy, và không để lộ nội dung hay sự tồn tại của trang đó

#### Scenario: Hai người hỏi cùng câu
- **WHEN** hai người có quyền khác nhau cùng hỏi một câu
- **THEN** mỗi người chỉ nhận câu trả lời dựa trên phần tài liệu mình được xem

### Requirement: Trích dẫn nguồn theo khối

Hệ thống SHALL kèm theo câu trả lời các trích dẫn trỏ tới khối cụ thể đã dùng, và SHALL cho
người dùng mở thẳng tới khối đó.

#### Scenario: Mở trích dẫn
- **WHEN** người dùng bấm vào một trích dẫn trong câu trả lời
- **THEN** hệ thống mở đúng trang và cuộn tới đúng khối được trích

#### Scenario: Nhiều nguồn cho một câu trả lời
- **WHEN** câu trả lời tổng hợp từ ba trang
- **THEN** cả ba nguồn đều được liệt kê

### Requirement: Che định danh cả ở câu hỏi và ngữ cảnh

Hệ thống MUST đưa cả câu hỏi và đoạn ngữ cảnh qua lớp che định danh trước khi gửi tới mô hình,
và SHALL khôi phục chỗ giữ trong câu trả lời.

#### Scenario: Ngữ cảnh chứa danh sách nhân sự
- **WHEN** đoạn ngữ cảnh chứa tên và số điện thoại nhân sự
- **THEN** văn bản rời hệ thống đã được che, còn câu trả lời hiện ra vẫn đúng tên và số gốc

### Requirement: Hỏi đáp trên tiếng Việt không dấu

Hệ thống SHALL trả lời được khi người dùng đặt câu hỏi không dấu.

#### Scenario: Câu hỏi không dấu
- **WHEN** người dùng hỏi "ngan sach du an bao nhieu"
- **THEN** hệ thống hiểu và trả lời như với câu hỏi có dấu
