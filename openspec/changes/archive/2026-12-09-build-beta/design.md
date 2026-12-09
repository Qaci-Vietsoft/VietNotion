# Design

## Context

Đợt Beta chồng lên bản nền do `build-mvp` để lại. Mọi quyết định của đợt MVP về server, phân
quyền và lớp che định danh vẫn giữ nguyên; tài liệu này chỉ ghi những quyết định mới.

## Goals / Non-Goals

Mục tiêu: nâng tìm kiếm lên ba nguồn tín hiệu, mở ba đường ra ngoài mà không nới lỏng phân
quyền, và hoàn thiện bảng dữ liệu.

Không làm: thay tầng lưu trữ, đổi cách đồng bộ, hay sửa lớp che định danh đã chốt ở đợt MVP.

## Decisions

### Một tầng truy xuất cho cả tìm kiếm và hỏi đáp

Truy vấn đi qua ba nguồn tín hiệu rồi gộp lại: khớp từ khóa (BM25 với bộ tách từ tự viết, bỏ dấu
và giữ thêm trường có dấu để ưu tiên khớp đúng dấu, lập chỉ mục thêm bigram âm tiết để cụm từ
liền nhau xếp trên cụm rải rác), khớp ngữ nghĩa (vector trong Qdrant), và
PageRank cá nhân hóa trên đồ thị liên kết giữa các trang. Ba danh sách gộp bằng RRF rồi rerank
top-k. Lọc quyền áp trước khi truy xuất, không lọc sau.

Lọc trước chứ không lọc sau: lọc sau làm số đếm kết quả rò rỉ sự tồn tại của trang bị giới hạn,
điều mà spec `search-data/vietnamese-search` cấm.

Đã cân nhắc: chỉ BM25 thì không trả lời được truy vấn khác chữ cùng ý; chỉ vector thì trượt mã
lỗi và tên riêng hiếm.

### Ba đường mới ra ngoài dùng chung một hàm kiểm quyền

API công khai, cổng MCP và liên kết chia sẻ công khai đều là đường cho người hoặc máy ngoài
chạm vào dữ liệu. Cả ba gọi đúng hàm kiểm quyền mà đợt MVP đã dựng, thay vì tự kiểm lấy.

Lý do: ba bản kiểm quyền song song thì chỉ cần một bản quên cập nhật là thủng. Đã cân nhắc cho
mỗi đường một lớp kiểm riêng để tối ưu tốc độ, nhưng chênh lệch không đáng so với rủi ro.

### PlantUML chạy ngoài máy chủ chính

Mermaid là thư viện JavaScript nên dựng hình ngay trên máy người dùng, nội dung sơ đồ không
cần rời máy. PlantUML cần Java, nên chạy trong một tiến trình riêng có hạn thời gian và tắt
được, không nhúng vào máy chủ.

PlantUML có nhiều bản với giấy phép khác nhau, nên bản dùng và giấy phép của nó phải ghi trong
tài liệu sản phẩm và được CI kiểm lại mỗi lần đóng gói.

Đã cân nhắc gọi một dịch vụ dựng hình công khai cho gọn, nhưng làm vậy là gửi nội dung sơ đồ
của người dùng ra máy chủ bên thứ ba.

## Risks / Trade-offs

Thêm vector và đồ thị liên kết có thể làm tệ đi những truy vấn mà khớp từ khóa vốn đã đúng.
Giảm rủi ro bằng cách đo Recall@k và nDCG so với mốc đợt MVP trước khi bật mặc định.

Cổng MCP cho tác tử tự động ghi dữ liệu, nên một tác tử lỗi có thể sửa hàng loạt. Giảm rủi ro
bằng giới hạn nhịp gọi, nhật ký mọi lời ghi, và thu hồi cấp phép có hiệu lực ngay.

## Migration Plan

Dữ liệu từ đợt MVP giữ nguyên. Chỉ mục vector dựng lần đầu ở tiến trình nền, trong lúc đó tìm
kiếm vẫn chạy bằng khớp từ khóa.

## Open Questions

Mô hình nhúng tiếng Việt nào và chạy ở đâu, quyết định sau khi đo trên dữ liệu thật.
