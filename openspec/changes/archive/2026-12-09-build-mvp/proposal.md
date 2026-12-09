# Proposal

## Why

VietNotion bắt đầu từ thư mục trống. Hai bảng đã chốt ở gốc repo quyết định phạm vi: `vietnotion_technical.csv` nêu kiến trúc mục
tiêu của từng tính năng, `vietnotion_mapping.csv` đối chiếu VietNotion với OneNote, Loop, Docs,
Keep và Sites rồi xếp mỗi dòng vào một đợt. Ba thay đổi `build-mvp`, `build-beta` và `build-ga`
ứng với ba đợt đó.

Đợt MVP phải chạy được một mình: người dùng đăng nhập, soạn trang, cùng sửa, tìm kiếm và xuất
dữ liệu mà không cần gì từ hai đợt sau. Phần khó nhất không nằm ở từng tính năng mà ở chỗ chúng
gặp nhau, nên phân quyền và lớp che định danh phải làm ngay trong đợt này.

## What Changes

Phân quyền làm trước tiên. Tài khoản, không gian nhóm và quyền theo từng trang là nền của mọi
tính năng khác, nên thêm vào sau sẽ phải sửa lại mọi đường đọc ghi.

Hai phần cắt ngang được tách ra để làm một lần rồi dùng chung: tầng truy xuất sẽ phục vụ cả tìm
kiếm lẫn hỏi đáp, và lớp che định danh mà mọi tính năng AI phải đi qua trước khi gọi mô hình.
Đợt này mới dùng tầng truy xuất cho tìm kiếm từ khóa, nhưng giao diện của nó được định hình
ngay để đợt Beta chồng khớp ngữ nghĩa lên mà không phải viết lại.

Ngoài phạm vi đợt này: mọi dòng bảng đối chiếu xếp vào Beta hoặc GA, nhận xét dạng luồng thảo
luận, thư viện mẫu dùng chung toàn tổ chức, và quản trị cấp tổ chức.

## Capabilities

### New Capabilities

| Tính năng | Vị trí spec | Mô tả |
|---|---|---|
| **Trang và khối** | | |
| | `page-tree` | Cây trang lồng nhau không giới hạn cấp, di chuyển, thùng rác, khôi phục. |
| | `block-editor` | Tài liệu là chuỗi khối có định danh, nội dung khối, toggle, callout, tệp đính kèm. |
| | `block-input` | Lệnh gạch chéo, kéo thả khối, gõ và dán Markdown, không vỡ Telex và VNI. |
| | `math-blocks` | Khối công thức toán viết bằng LaTeX, giữ nguyên văn khi xuất file. |
| | `code-blocks` | Khối mã có tô màu cú pháp, tắt phím tắt Markdown bên trong. |
| | `page-links` | Liên kết giữa các trang theo định danh, liên kết ngược lọc theo quyền. |
| | `embeds` | Nhúng nội dung ngoài qua oEmbed và Open Graph, chặn truy cập mạng nội bộ. |
| | `templates` | Đánh dấu cây trang làm mẫu, tạo trang từ mẫu, bộ mẫu sẵn cho sinh viên. |
| **Cơ sở dữ liệu** | | |
| | `database-tables` | Bảng dữ liệu mà mỗi hàng là một trang, cột có kiểu, đổi kiểu an toàn. |
| | `database-views` | Chế độ xem bảng, kanban và danh sách trên cùng một nguồn dữ liệu. |
| | `filter-sort-group` | Lọc AND và OR, sắp xếp đúng chữ cái tiếng Việt, nhóm theo giá trị cột. |
| **Cộng tác** | | |
| | `realtime-editing` | Nhiều người sửa đồng thời bằng CRDT, thấy con trỏ của nhau. |
| | `comments-mentions` | Nhận xét neo theo đoạn văn, nhắc tên, thông báo. |
| | `workspaces-permissions` | Không gian nhóm, vai trò, phân quyền theo trang, hàm kiểm quyền dùng chung. |
| | `version-history` | Phiên bản theo đợt sửa, khác biệt theo khối, khôi phục. |
| **Tìm kiếm và dữ liệu** | | |
| | `vietnamese-search` | Khớp từ khóa không dấu và cụm âm tiết liền nhau, lọc quyền trước khi truy xuất. |
| | `data-import` | Nhập từ Notion, Word, Markdown, CSV ở tiến trình nền. |
| | `data-export` | Xuất PDF, Markdown, HTML theo quyền người xuất. |
| | `offline-sync` | Dùng ngoại tuyến và đồng bộ phần thay đổi khi có mạng. |
| **Trợ lý AI** | | |
| | `pii-shield` | Che định danh trước khi gửi cho mô hình và khôi phục ở đầu ra, dùng chung cho mọi tính năng AI. |
| | `in-page-writing` | Viết, tóm tắt, dịch trên phần nội dung được chọn trong trang. |
| **Tích hợp F-Eco** | | |
| | `feco-sso` | Đăng nhập một lần bằng tài khoản F-Eco qua OIDC có PKCE. |
| | `feco-distribution` | Phát hành và cập nhật qua F-Launcher, bản web và bản di động. |
| | `feco-notifications` | Đẩy thông báo qua trung tâm thông báo F-Eco. |
