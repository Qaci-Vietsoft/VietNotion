# pii-shield Specification

## Purpose

**Đợt:** MVP

Lớp che định danh cá nhân đứng trước mọi lần gọi mô hình ngôn ngữ, và khôi phục lại ở đầu ra.
Tách ra từ phần mô tả lặp ở ba dòng Trợ lý AI của bảng tính năng, để ba tính năng AI dùng chung
một hành vi và một bộ tiêu chí đo.

## Requirements

### Requirement: Mọi văn bản gửi tới mô hình ngôn ngữ phải đi qua lớp che

Hệ thống MUST đưa mọi văn bản gửi tới mô hình ngôn ngữ ngoài đi qua lớp che định danh, không có
đường đi vòng, kể cả câu hỏi của người dùng, ngữ cảnh lấy từ tài liệu và nội dung mẫu nhắc.

#### Scenario: Ngữ cảnh lấy từ tài liệu có định danh
- **WHEN** đoạn tài liệu được lấy làm ngữ cảnh có chứa số căn cước
- **THEN** văn bản rời hệ thống không còn số căn cước đó

#### Scenario: Định danh nằm trong câu hỏi
- **WHEN** người dùng gõ số điện thoại ngay trong câu hỏi
- **THEN** số đó được thay bằng chỗ giữ trước khi gửi đi

### Requirement: Nhận dạng định danh theo quy ước Việt Nam

Hệ thống SHALL nhận dạng tối thiểu các loại định danh: số căn cước công dân, mã số thuế, số bảo
hiểm xã hội, số điện thoại, biển số xe, địa chỉ thư điện tử và tên người.

#### Scenario: Nhiều loại trong một đoạn
- **WHEN** một đoạn chứa số căn cước, số điện thoại và biển số xe
- **THEN** cả ba được thay bằng chỗ giữ đúng loại

### Requirement: Bắt được định danh viết biến dạng

Hệ thống SHALL nhận dạng định danh cả khi được viết biến dạng, gồm viết không dấu, đọc số bằng
chữ, và một dãy số bị tách qua nhiều câu.

#### Scenario: Số đọc bằng chữ
- **WHEN** số điện thoại được viết dưới dạng chữ đọc từng số
- **THEN** hệ thống nhận ra và che như với dãy số thường

#### Scenario: Dãy số bị tách
- **WHEN** một số căn cước bị tách làm hai phần nằm ở hai câu liền nhau
- **THEN** hệ thống nhận ra cả dãy và che toàn bộ

#### Scenario: Tên viết không dấu
- **WHEN** tên người được viết không dấu
- **THEN** hệ thống nhận ra và che như tên có dấu

### Requirement: Chỗ giữ nhất quán trong một phiên

Hệ thống SHALL thay mỗi định danh bằng một chỗ giữ, và MUST dùng cùng một chỗ giữ cho cùng một
định danh trong suốt một phiên làm việc.

#### Scenario: Một người xuất hiện nhiều lần
- **WHEN** cùng một tên xuất hiện ở ba đoạn khác nhau trong một phiên
- **THEN** cả ba lần dùng cùng một chỗ giữ, nên mô hình hiểu được đó là một người

#### Scenario: Hai người khác nhau
- **WHEN** hai tên khác nhau xuất hiện trong cùng một đoạn
- **THEN** mỗi tên có một chỗ giữ riêng, không trộn lẫn

### Requirement: Khôi phục định danh ở đầu ra

Hệ thống SHALL thay chỗ giữ trong kết quả của mô hình về lại giá trị gốc trước khi hiện cho
người dùng, và MUST chỉ khôi phục cho người có quyền xem nguồn chứa định danh đó.

#### Scenario: Kết quả chứa chỗ giữ
- **WHEN** mô hình trả về câu có chứa chỗ giữ
- **THEN** người dùng thấy giá trị gốc thay cho chỗ giữ

#### Scenario: Chỗ giữ lạ trong kết quả
- **WHEN** mô hình bịa ra một chỗ giữ không có trong bảng ánh xạ
- **THEN** hệ thống không khôi phục gì cho chỗ giữ đó và không để lộ giá trị nào

### Requirement: Bảng ánh xạ không rời máy chủ

Hệ thống MUST giữ bảng ánh xạ giữa chỗ giữ và giá trị gốc trong bộ nhớ của phiên, MUST không gửi
bảng đó ra ngoài, và MUST xóa khi phiên kết thúc.

#### Scenario: Phiên kết thúc
- **WHEN** phiên làm việc kết thúc
- **THEN** bảng ánh xạ của phiên bị xóa và không khôi phục lại được

### Requirement: Giữ vị trí để khôi phục đúng chỗ trong văn bản gốc

Hệ thống SHALL giữ ánh xạ vị trí giữa văn bản đã chuẩn hóa để nhận dạng và văn bản gốc, sao cho
việc che và khôi phục không làm lệch phần còn lại của văn bản.

#### Scenario: Văn bản có dấu và ký tự nhiều byte
- **WHEN** định danh nằm giữa đoạn văn tiếng Việt có dấu
- **THEN** sau khi che và khôi phục, phần văn bản còn lại giống hệt bản gốc

### Requirement: Đo được chất lượng che

Hệ thống SHALL đo và báo cáo được tỉ lệ định danh lọt ra ngoài, chất lượng kết quả sau khi che
so với không che, và độ trễ lớp che thêm vào, trên một bộ dữ liệu kiểm thử cố định.

#### Scenario: Chạy bộ kiểm thử
- **WHEN** bộ dữ liệu kiểm thử được chạy qua lớp che
- **THEN** báo cáo nêu tỉ lệ lọt, chất lượng kết quả và độ trễ thêm vào, theo từng loại định danh

### Requirement: Dừng lại khi lớp che hỏng

Hệ thống MUST không gửi gì tới mô hình ngôn ngữ khi lớp che gặp lỗi, và SHALL báo lỗi cho người
dùng thay vì gửi văn bản chưa che.

#### Scenario: Thành phần nhận dạng không chạy được
- **WHEN** một thành phần của lớp che gặp lỗi
- **THEN** yêu cầu bị dừng, không văn bản nào được gửi đi, và người dùng nhận được thông báo lỗi

### Requirement: Công cụ AI dòng lệnh đã đăng nhập trên máy chủ

Khi người vận hành đặt `VIETNOTION_LLM_CLI` là `claude`, `codex` hoặc `gemini`, hệ thống SHALL gửi
văn bản tới Claude Code, Codex hoặc Gemini CLI đã đăng nhập trên máy chủ, không cần API key. Văn bản
MUST đi qua lớp che như mọi nhà cung cấp khác và chỉ được viết vào stdin, không vào tham số dòng lệnh.
Công cụ của AI (đọc tệp, chạy lệnh) MUST bị tắt; tiến trình con MUST chạy trong một thư mục tạm rỗng,
bị dừng khi quá giờ hoặc khi yêu cầu bị huỷ. Hệ thống MUST không tự cài công cụ, không tự đăng nhập
và không đọc token của công cụ.

#### Scenario: Công cụ đã đăng nhập
- **WHEN** người dùng hỏi Copilot và máy chủ dùng `VIETNOTION_LLM_CLI=claude`
- **THEN** văn bản gửi tới Claude Code chỉ chứa chỗ giữ thay cho định danh, câu trả lời được khôi phục
  rồi hiện ra, và đầu khung AI ghi "Claude Code · tài khoản trên máy"

#### Scenario: Công cụ chưa đăng nhập
- **WHEN** công cụ trên máy chủ chưa đăng nhập
- **THEN** đầu khung AI ghi "chưa đăng nhập trên máy chủ" kèm lệnh đăng nhập, và lỗi trả về nêu rõ lệnh cần chạy

#### Scenario: Codex từ chối mô hình mặc định
- **WHEN** Codex báo mô hình không dùng được với tài khoản
- **THEN** hệ thống thử lần lượt các mô hình trong danh sách của Codex và nhớ mô hình đã trả lời được
