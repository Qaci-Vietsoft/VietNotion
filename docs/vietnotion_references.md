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
