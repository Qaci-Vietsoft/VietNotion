# Proposal

## Why

Đợt MVP đã cho một sản phẩm dùng được nhưng chưa trả lời được truy vấn khác chữ cùng ý, chưa mở
dữ liệu cho hệ thống ngoài, và chưa có bảng dữ liệu đủ mạnh để thay công cụ quản lý công việc.
Hai bảng đã chốt ở gốc repo quyết định phạm vi: `vietnotion_technical.csv` nêu kiến trúc mục
tiêu của từng tính năng, `vietnotion_mapping.csv` đối chiếu VietNotion với OneNote, Loop, Docs,
Keep và Sites rồi xếp mỗi dòng vào một đợt. Ba thay đổi `build-mvp`, `build-beta` và `build-ga`
ứng với ba đợt đó.

## What Changes

Chồng lên bản nền do `build-mvp` để lại, không viết lại phần đã có.

Tìm kiếm được bổ sung hai nguồn tín hiệu nữa là khớp ngữ nghĩa và đồ thị liên kết, gộp với khớp
từ khóa đã có bằng RRF rồi rerank. Hỏi đáp toàn không gian dùng lại đúng tầng truy xuất đó nên
thừa hưởng nguyên luật phân quyền.

Bảng dữ liệu được bổ sung quan hệ, cột tổng hợp, công thức và tự động hóa, cùng ba chế độ xem
còn thiếu là lịch, thư viện và dòng thời gian.

Ba đường mới mở ra ngoài trong đợt này là API công khai, cổng MCP và liên kết chia sẻ công
khai. Cả ba đi qua cùng hàm kiểm quyền với phần còn lại, và nhóm nghiệm thu cuối đợt có một
việc riêng để dò lại các đường đó.

Ngoài phạm vi đợt này: mọi dòng bảng đối chiếu xếp vào GA.

## Capabilities

### New Capabilities

| Tính năng | Vị trí spec | Mô tả |
|---|---|---|
| **Trang và khối** | | |
| | `diagram-blocks` | Sơ đồ Mermaid và PlantUML, dựng hình tách tiến trình, kiểm giấy phép khi đóng gói. |
| | `reading-mode` | Chế độ đọc, chỉnh cỡ chữ và bề rộng cột, không cắt dấu tiếng Việt. |
| **Cơ sở dữ liệu** | | |
| | `database-views` | Bổ sung chế độ xem lịch, thư viện và dòng thời gian. |
| | `relations-rollups-formulas` | Quan hệ giữa các bảng, cột tổng hợp, công thức, phát hiện tham chiếu vòng. |
| | `automations` | Quy tắc khi A thì làm B, chạy qua outbox, chặn vòng lặp, có nhật ký. |
| **Cộng tác** | | |
| | `public-sharing` | Liên kết công khai chỉ đọc, mật khẩu, hạn dùng, thu hồi, cảnh báo định danh cá nhân. |
| **Tìm kiếm và dữ liệu** | | |
| | `vietnamese-search` | Bổ sung khớp ngữ nghĩa và tín hiệu đồ thị liên kết, gộp bằng RRF rồi rerank. |
| | `public-api` | REST API có token giới hạn quyền, webhook có chữ ký. |
| | `mcp-gateway` | Cổng MCP cho tác tử ngoài, chạy dưới quyền người cấp phép, có nhật ký. |
| **Trợ lý AI** | | |
| | `workspace-qa` | Hỏi đáp trên toàn bộ tài liệu của không gian, trích dẫn nguồn theo khối. |
| | `column-autofill` | Tự điền cột bảng dữ liệu, ép đúng kiểu cột, xem trước rồi mới ghi. |
| **Tích hợp F-Eco** | | |
| | `feco-app-interop` | Chèn thông tin cuộc họp lấy từ VietCalendar vào trang. |
