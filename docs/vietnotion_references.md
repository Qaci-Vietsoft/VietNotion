# App tham khảo cho VietNotion

Tra ngày 07/12/2026, chủ yếu từ trang GitHub và trang sản phẩm. Chưa cài thử app nào.

## So sánh

| App | Điểm đáng học | Công nghệ | Giấy phép |
|---|---|---|---|
| [Notion](https://www.notion.com/product/enterprise-search) | hỏi đáp có trích dẫn, chỉ trả lời từ nội dung người hỏi có quyền xem, tìm cả trong Slack, Drive, Jira | đóng | thương mại |
| [AFFiNE](https://github.com/toeverything/AFFiNE) | tài liệu và bảng trắng chung một nơi, lưu dữ liệu trên máy trước | Rust, React, Yjs và y-octo, BlockSuite | phần lớn MIT, backend theo [giấy phép riêng](https://raw.githubusercontent.com/toeverything/AFFiNE/canary/LICENSE) |
| [AppFlowy](https://github.com/AppFlowy-IO/AppFlowy) | kanban, cơ sở dữ liệu, app di động | Flutter, Rust | AGPL-3.0 |
| [Docmost](https://github.com/docmost/docmost) | wiki đầy đủ: cây trang, phân quyền, nhận xét, lịch sử, nhập từ Notion | monorepo client và server | AGPL-3.0, phần doanh nghiệp giấy phép riêng |
| [Outline](https://github.com/outline/outline) | wiki nhóm gọn, soạn thảo thời gian thực | React, Node.js | BSL 1.1 |
| [La Suite Docs](https://github.com/suitenumerique/docs) | dự án của chính phủ Pháp và Đức, có ngoại tuyến, phân quyền chi tiết, AI cắm model tùy chọn | Django, Next.js, BlockNote, Yjs | MIT, riêng một số tính năng dùng gói GPL |
| [SiYuan](https://github.com/siyuan-note/siyuan) | liên kết tới từng khối, liên kết hai chiều, tìm theo ngữ nghĩa và trong file đính kèm | Go, SQLite | AGPL-3.0 |

## Rút ra cho VietNotion

1. **Cân nhắc BlockNote cho phần soạn thảo.** [BlockNote](https://github.com/TypeCellOS/BlockNote) dựng sẵn khối trên TipTap và ProseMirror, lõi theo MPL-2.0 nên dùng được cho sản phẩm đóng. Các gói `xl-*` là GPL-3.0. Bảng technical hiện ghi TipTap, đổi sang BlockNote có thể đỡ công làm menu / và kéo thả.
2. **Yjs là lựa chọn phổ biến.** AFFiNE và La Suite Docs đều dùng.
3. **Cẩn thận giấy phép.** Học thiết kế thì được, còn chép mã từ dự án AGPL hoặc BSL cần hỏi pháp chế trước.
4. **Phần doanh nghiệp là phần có giá.** Docmost để SSO, phân quyền theo trang, API, AI và cơ sở dữ liệu ở bản trả phí. Đây đều là tính năng VietNotion đang định làm.
5. **Điểm khác biệt nên giữ:** tìm tiếng Việt không dấu, che định danh Việt Nam trước khi gửi LLM, tích hợp F-Eco. Các trang đã đọc không nêu hai điểm đầu, nhưng tôi chưa kiểm tra kỹ nên đừng ghi là "chưa ai làm".

## Nên dùng thử

1. Docmost, để xem một wiki doanh nghiệp tự host đầy đủ gồm những gì.
2. La Suite Docs, vì cách ghép BlockNote với Yjs gần với thiết kế của mình.
3. Notion, làm chuẩn trải nghiệm soạn thảo và hỏi đáp.

## App trả phí: họ giải bài toán gì cho doanh nghiệp

Tra ngày 12/12/2026, theo hướng mentor chốt ngày 11/12. Chưa cài thử app nào.

**Tách hai loại giới hạn.** Phần lớn cái người ta kể về Notion là giới hạn thương mại: chặn 5.000
block ở gói miễn phí, 512 MB file, lịch sử 7 ngày, SSO và phân quyền chi tiết khoá sau gói Business
20 USD/người/tháng. Đó là cách họ bán gói, không phải chỗ họ làm không được. Làm "không giới hạn
block" không phải tính năng demo được. Chỗ đáng nhắm là giới hạn sản phẩm: thứ họ không làm được dù
trả bao nhiêu tiền.

**Nhưng giới hạn sản phẩm cũng không phải tiêu chí chọn việc.** Doanh nghiệp mua để giải bài toán
nghiệp vụ, không mua vì app kia còn thiếu gì. Bốn bài toán họ thực sự cần: quản lý tài liệu, quản lý
tri thức, quản lý công việc, và phối hợp giữa nhân viên.

### Mức đáp ứng nghiệp vụ

| Nghiệp vụ | Notion | Obsidian | OneNote | Confluence |
|---|---|---|---|---|
| Soạn thảo tài liệu | mạnh | mạnh | mạnh | mạnh |
| Company Wiki | mạnh | khá | cơ bản | mạnh |
| Quản lý dự án, công việc | mạnh | qua plugin | hạn chế | khá |
| Database tùy chỉnh | mạnh | khá, qua Bases/plugin | hạn chế | khá |
| Cộng tác đội nhóm | mạnh | **hạn chế: không đồng sửa thời gian thực** | khá | mạnh |
| Phân quyền | mạnh, nhưng khoá sau gói trả phí | **hạn chế: cách lách là tách vault, làm đứt tìm kiếm** | khá | mạnh |
| Liên kết tri thức | khá | mạnh | cơ bản | khá |
| Viết tay | **không có** | qua plugin | **mạnh nhất** | hạn chế |

Giới hạn sản phẩm đáng ghi nhớ: Notion không có bút viết tay và ngoại tuyến chỉ tải sẵn trang gần
đây với trang ghim; Obsidian không có đồng sửa thời gian thực và không phân quyền theo trang;
OneNote định dạng đóng, không Markdown, không database, tìm kiếm bị phàn nàn là không xếp theo thứ
tự.

**Đối thủ thật ở Việt Nam là Confluence và SharePoint, không phải Notion hay Obsidian.** Doanh
nghiệp đã trả tiền Microsoft 365 thì có SharePoint sẵn trong đó. Câu phải trả lời được là "tại sao
không dùng SharePoint", và câu trả lời phải là tìm tiếng Việt, AI an toàn trên dữ liệu nội bộ, dữ
liệu đặt trong nước — không phải bút, không phải block.

### Dùng hằng ngày và quyết định mua là hai nhóm khác nhau

| Nhân viên dùng hằng ngày | Doanh nghiệp cân nhắc khi mua |
|---|---|
| soạn thảo, ghi chú họp, quản lý công việc, tìm kiếm, bình luận, database, chia sẻ tài liệu | phân quyền, bảo mật dữ liệu, quản trị workspace, audit log, backup và phục hồi, tích hợp hệ thống, triển khai nội bộ |

Audit log gần như không ai dùng hằng ngày nhưng là điều kiện bắt buộc để vào một số doanh nghiệp
lớn. Ngược lại nhân viên dùng trình soạn thảo mỗi ngày mà không quan tâm kiến trúc bảo mật.

### Hai chỗ hở trong bảng feature của nhóm

Đối chiếu bốn bài toán nghiệp vụ trên với 25 dòng trong `vietnotion_mapping.csv`:

1. **Quản lý dự án và công việc gần như không có dòng nào.** Giao việc, deadline, trạng thái, mức
   ưu tiên, việc con, phụ thuộc giữa các việc — không dòng nào phụ trách. Cả bảng chỉ có đúng một
   chỗ nhắc tới, nằm bên trong dòng "Cơ sở dữ liệu / Tự động hóa" ở đợt Beta: "đổi trạng thái thì
   giao việc". Trong khi đây là một trong bốn bài toán chính. Cần mentor chốt: VietNotion có làm
   quản lý công việc hay để app khác trong bộ lo?
2. **Nhóm "quyết định mua" gần như trống.** Tìm cả bảng: audit log 0 dòng, backup và phục hồi 0
   dòng, SSO 0 dòng, triển khai nội bộ 0 dòng, quy trình phê duyệt 0 dòng. Chỉ có dòng Developer
   (API, webhook, cổng MCP, đợt Beta) thuộc nhóm tích hợp. Bảng hiện xếp rất tốt cho cột trái của
   bảng trên và gần như bỏ cột phải.

### Vị trí của viết tay

Hạ xuống P2, và bảng feature của nhóm đã xếp vậy từ trước: dòng viết tay nằm ở **đợt GA**, cùng
nhóm với ghi âm gỡ băng và web clipper. Lập luận "không ai ghép bút với Markdown và phân quyền" là
lập luận về tính mới, không phải về nhu cầu. Theo phân khúc: công ty phần mềm thấp, ngân hàng thấp
đến trung bình, trường học rất cao, viện nghiên cứu và ngành kỹ thuật cao. Hướng mentor chốt là
doanh nghiệp, nên viết tay là lợi thế ở ngành đặc thù, không phải lý do khiến doanh nghiệp chọn
VietNotion. Giữ khối viết tay đã làm, chưa làm nhận dạng chữ.

Lưu ý một mâu thuẫn để mentor quyết: dòng Mẫu ở đợt MVP ghi "mẫu sinh viên (ghi chép môn học, đồ án
nhóm, kế hoạch học kỳ)". Mẫu sinh viên và viết tay là tính năng cho trường học, không cho doanh
nghiệp. Nếu đối tượng là doanh nghiệp thì hai dòng này thuộc một người mua khác.

### Phân biệt điều kiện tham gia và lợi thế

| Tính năng | Vai trò |
|---|---|
| Trình soạn thảo, database, đồng sửa thời gian thực, phân quyền | điều kiện để được coi là nghiêm túc |
| Quản lý dự án và công việc | mở rộng phạm vi nghiệp vụ |
| Tìm kiếm tiếng Việt | lợi thế bản địa |
| Hỏi đáp AI có kiểm soát quyền, che PII | lợi thế khai thác tri thức an toàn |
| Triển khai nội bộ | lợi thế bán cho doanh nghiệp |
| Nhận dạng chữ viết tay | lợi thế ở ngành đặc thù |

Thứ tự nên theo: làm xong nhóm điều kiện trước, vì doanh nghiệp cần hệ thống phục vụ được công việc
trước khi cần công nghệ vượt trội. Nhóm lợi thế là thứ chốt được hợp đồng, và hai cái đầu trong đó
đã có nền trong repo: đặc tả `openspec/specs/collaboration/workspaces-permissions` quy định "một hàm
kiểm quyền dùng chung cho giao diện, API, tìm kiếm, hỏi đáp, xuất file", và `vietnotion/crates/pii-shield`
đã chạy, commit `8332f7b` hiện nguyên văn phần gửi tới mô hình để kiểm bằng mắt.

### Độ tin cậy của phần này

Giá và danh sách gói Notion lấy từ trang chính thức. Giới hạn của Obsidian và OneNote chủ yếu từ
blog review và blog của đối thủ, không phải tài liệu chính thức. Hai điểm **chưa xác nhận được**:
Obsidian cần giấy phép thương mại 50 USD/người/năm, và OneNote không hỗ trợ Markdown. Bảng mức đáp
ứng nghiệp vụ và thứ tự ưu tiên ở trên là **đánh giá định tính, không phải khảo sát khách hàng hay
số liệu tần suất sử dụng** — các case study của Notion và Atlassian đều do chính nhà cung cấp công
bố. Mang ra họp thì để ở mức đó.
