# diagram-blocks Specification

## Purpose

**Đợt:** Beta

Khối sơ đồ viết bằng chữ rồi dựng thành hình: Mermaid và PlantUML. Tương ứng dòng "Sơ đồ bằng
chữ: Mermaid, PlantUML"; cả OneNote lẫn Google Docs đều không có sẵn. Dòng này có ghi chú cân
nhắc giấy phép, nên spec dưới đây ràng buộc cả cách chạy lẫn điều kiện bật PlantUML.

## Requirements

### Requirement: Khối sơ đồ Mermaid

Hệ thống SHALL hỗ trợ khối sơ đồ nhận cú pháp Mermaid và dựng hình ngay trên máy người dùng.
Hệ thống MUST không gửi nội dung sơ đồ ra máy chủ ngoài để dựng hình.

#### Scenario: Dựng sơ đồ khối
- **WHEN** người dùng nhập một sơ đồ `graph TD` gồm bốn nút vào khối Mermaid
- **THEN** khối hiện sơ đồ bốn nút và nguyên văn chữ vẫn được giữ trong dữ liệu trang

#### Scenario: Cú pháp sai chỉ hỏng một khối
- **WHEN** nội dung Mermaid sai cú pháp
- **THEN** khối hiện nguyên văn kèm báo lỗi tại khối, các khối khác vẫn hiện bình thường

### Requirement: PlantUML chạy tách biệt và tắt được

PlantUML cần Java nên hệ thống SHALL chạy nó trong một tiến trình riêng tách khỏi máy chủ
chính, SHALL đặt hạn thời gian cho mỗi lần dựng hình, và SHALL cho phép quản trị viên tắt hẳn
khối PlantUML.

#### Scenario: Dựng hình quá hạn thì dừng
- **WHEN** một sơ đồ PlantUML chạy quá hạn thời gian đã đặt
- **THEN** tiến trình dựng hình bị dừng, khối báo quá hạn, và máy chủ chính không bị ảnh hưởng

#### Scenario: Quản trị viên tắt PlantUML
- **WHEN** quản trị viên tắt khối PlantUML cho cả không gian
- **THEN** lệnh chèn khối PlantUML không còn trong danh sách và các khối cũ hiện nguyên văn chữ

### Requirement: Giấy phép của bộ dựng hình phải được ghi rõ

Hệ thống SHALL ghi tên và giấy phép của từng bộ dựng hình đang dùng trong tài liệu sản phẩm, và
MUST không đóng gói kèm bản PlantUML có giấy phép không cho phép dùng trong sản phẩm thương mại.

#### Scenario: Kiểm giấy phép khi đóng gói
- **WHEN** bản phát hành được đóng gói
- **THEN** danh sách bộ dựng hình kèm giấy phép có trong bản phát hành và không có bản nào thuộc nhóm bị cấm
