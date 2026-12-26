# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Web app chạy trong trình duyệt và PWA trên điện thoại; ứng dụng máy tính Windows/macOS là vỏ Tauri mở cùng bản web.)

## Users

Người Việt ở **mọi lứa tuổi** cần một chỗ ghi chú và sắp xếp việc của mình: ghi chép cá nhân, việc nhà, học, công việc, làm chung với nhóm nhỏ. Không nhắm riêng học sinh hay riêng dân văn phòng.

Trọng tâm thiết bị: **máy tính và điện thoại đều là hạng nhất**. Người dùng mở trên máy tính để viết dài, sắp xếp; mở trên điện thoại để xem nhanh, ghi vội, đánh dấu việc xong. Mọi màn hình phải dùng tốt ở cả hai.

## Product Purpose

Sổ tay và không gian làm việc tri thức viết cho tiếng Việt: trang theo khối, bảng dữ liệu, thư viện mẫu, tìm kiếm không dấu, chia sẻ và phân quyền theo trang, sửa chung thời gian thực, trợ lý AI trả lời trên chính ghi chú của người dùng. Thành công là người dùng ghi được ngay, tìm lại được, và tin rằng dữ liệu của mình an toàn.

## Positioning

- Hiểu tiếng Việt từ gốc: gõ không dấu vẫn tìm ra ("quy trinh nghi phep" → "Quy trình nghỉ phép"); lệnh "/" gõ được tiếng Việt.
- Che thông tin định danh (tên, CCCD, số điện thoại, mã số thuế, email) trước khi gửi cho mô hình ngôn ngữ; AI có dẫn nguồn và nói "không tìm thấy" khi không có.
- Viết thử ngay trên web, không cần tài khoản; đăng nhập thì ghi chú nháp thành trang riêng tư.
- Mã nguồn mở (MIT); xuất toàn bộ ra Markdown bất cứ lúc nào.
- Một app trong hệ VietSoft (cửa hàng phần mềm Việt Nam, F-EcoSystem).

## Operating Context

- Bản web: https://vietnotion-qaci.pages.dev; máy chủ Rust/axum, PostgreSQL (Neon, Singapore), Azure (Malaysia West).
- Đăng nhập Google hoặc email (Firebase Authentication).
- Ứng dụng máy tính phát hành qua cửa hàng VietSoft (`desktop/f-app.toml`).
- Dùng được khi mất mạng với trang đã mở; có mạng lại thì tự đồng bộ.

## Capabilities and Constraints

- Trang theo khối (BlockNote): tiêu đề, danh sách, việc cần làm, bảng, công thức, mã, sơ đồ Mermaid/PlantUML, bảng vẽ.
- Bảng dữ liệu nhiều kiểu xem: bảng, kanban, danh sách, lịch, thư viện, dòng thời gian; lọc, sắp xếp, nhóm, công thức, tự động hoá.
- 45 mẫu tiếng Việt chia 9 nhóm; nhập Notion (.zip), Word (.docx), Markdown, CSV; xuất Markdown, HTML, PDF, ZIP.
- Chia sẻ 4 mức quyền, trang con theo quyền cha, bình luận @, lịch sử phiên bản, thùng rác, xuất bản ra web.
- Trợ lý AI chỉ hiện khi máy chủ đã cấu hình hoặc người dùng tự gắn khoá API riêng (Claude, OpenAI, Gemini; khoá chỉ giữ trong tab).
- Trang mới mặc định riêng tư.
- Chưa có: bản tiếng Anh của giao diện; số liệu người dùng công khai.

## Brand Commitments

- Tên: **VietNotion**. Logo chính thức: `VietSoft/assets/Apps/VietNotion.svg` (sổ tay trắng, dấu kẹp vàng #FFD184 trên nền xám than #3F4655). Dùng nguyên tệp, không vẽ lại.
- Theo design system **VietSoft** (`VietSoft/README.md`, `VietSoft/tokens.css`): nền xám rất nhạt, thẻ trắng, màu nhấn chàm #4338CA, Be Vietnam Pro, bo 8/12/20px, vùng bấm tối thiểu 44px, không gradient, chỉ một kiểu đổ bóng.
- Giọng văn VietSoft: tiếng Việt, câu ngắn, xưng "bạn", viết hoa như câu thường, nút bắt đầu bằng động từ, không cường điệu, không emoji, không dấu chấm than. Chỉ nói điều đã xác nhận.
- Người dùng tự chọn sáng/tối/theo máy và màu nhấn.

## Evidence on Hand

- Tính năng thật trong app (chạy được ở `#/viet-thu` không cần tài khoản).
- Chính sách riêng tư: `PRIVACY.md`.
- Ảnh chụp app: `docs/anh-store/`, `web/public/landing/` (ảnh landing cũ, chụp giao diện trước bản 1.7).
- Không có: lời chứng thực, số người dùng, báo chí, logo khách hàng. Không bịa.

## Product Principles

1. Ghi được ngay: từ lúc mở tới lúc gõ chữ đầu tiên phải ngắn nhất có thể, kể cả khi chưa có tài khoản.
2. Máy tính và điện thoại ngang nhau: không có tính năng chỉ đẹp trên một loại màn hình.
3. Chứng minh bằng chính sản phẩm, không bằng hiệu ứng: cho người ta thử thật thay vì xem minh hoạ.
4. Dữ liệu là của người dùng: riêng tư mặc định, xuất được, che định danh trước khi tới AI.
5. Nói thật, nói gọn: không hứa điều hệ thống chưa làm.

## Accessibility & Inclusion

- WCAG 2.2 AA: tương phản chữ ≥ 4,5:1, ô bấm ≥ 24px (44px trên màn hình cảm ứng), có skip link, mọi điều khiển có tên.
- Người lớn tuổi cũng dùng: chữ thân không nhỏ hơn 13px, nhãn bằng chữ đi cùng icon ở chỗ quan trọng.
- Tôn trọng "giảm chuyển động"; người dùng chỉnh cỡ chữ qua rem.
