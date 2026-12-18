# Chính sách riêng tư của VietNotion

Bản này áp dụng cho bản VietNotion chạy tại https://vietnotion-qaci.pages.dev và ứng dụng máy tính mở cùng bản đó.

## Dữ liệu chúng tôi lưu

- **Tài khoản:** đăng nhập bằng Google hoặc email qua Firebase Authentication. Chúng tôi giữ định danh đăng nhập (thường là email), tên hiển thị và ảnh đại diện do nhà cung cấp đăng nhập trả về.
- **Nội dung:** trang, bảng dữ liệu, bình luận, tệp đính kèm, lịch sử phiên bản và quyền chia sẻ bạn tạo ra. Nội dung nằm trong cơ sở dữ liệu PostgreSQL (Neon, khu vực Singapore), máy chủ ứng dụng chạy trên Microsoft Azure (khu vực Malaysia West).
- **Nhật ký:** nhật ký hoạt động của không gian (ai làm gì, lúc nào) cho quản trị viên không gian xem. Nhật ký không chứa nội dung trang.
- **Thống kê sử dụng:** mỗi ngày bạn dùng VietNotion, chúng tôi ghi số lần bạn dùng từng nhóm tính năng (ví dụ: soạn trang, bảng dữ liệu, trợ lý AI), gắn với mã tài khoản nội bộ. Chỉ có ngày, mã tài khoản, tên nhóm tính năng và số lần; không có nội dung, email hay địa chỉ IP. Nhóm phát triển dùng số liệu này để biết bao nhiêu người dùng và tính năng nào cần làm tốt hơn. Xoá tài khoản thì thống kê của bạn xoá theo.

## Trợ lý AI

Khi bạn dùng trợ lý AI (Hỏi VietNotion, viết, tóm tắt, dịch), văn bản bạn chọn và phần trích từ các trang bạn có quyền xem được **che thông tin định danh** (tên người, số căn cước, số điện thoại, mã số thuế, email…) trước khi gửi cho mô hình ngôn ngữ, và khôi phục ở kết quả. Mô hình do nhóm cấu hình: có thể là mô hình tự lưu trữ trên hạ tầng của nhóm, hoặc dịch vụ Gemini của Google. Hội thoại với trợ lý không được lưu trong VietNotion.

Bạn cũng có thể chọn **dịch vụ AI riêng bằng khoá API của chính bạn** (Claude của Anthropic, OpenAI hoặc Gemini của Google) trong hộp "Trợ lý AI". Khi đó:
- Khoá chỉ giữ trong trình duyệt, trong phiên hiện tại: đóng tab là mất. Mỗi lần hỏi, khoá đi kèm yêu cầu tới máy chủ VietNotion; máy chủ dùng nó cho đúng lần gọi đó rồi bỏ, **không lưu và không ghi nhật ký khoá**.
- Văn bản vẫn được che thông tin định danh như trên trước khi gửi tới dịch vụ bạn chọn. Dịch vụ đó xử lý dữ liệu theo điều khoản giữa bạn và họ, và chi phí tính vào tài khoản của khoá.

## Chúng tôi không làm

- Không bán dữ liệu, không hiển thị quảng cáo, không dùng nội dung của bạn để huấn luyện mô hình của chúng tôi.
- Không chia sẻ nội dung với người khác trừ khi bạn chia sẻ trang đó hoặc xuất bản ra web.

## Quyền của bạn

Bạn xuất toàn bộ phần mình xem được ra tệp Markdown bằng chức năng **Xuất toàn bộ**. Yêu cầu khác về dữ liệu của bạn, gửi tới nhóm phát triển qua https://github.com/Qaci-Vietsoft/VietNotion/issues.

*Cập nhật lần cuối: 17/12/2026.*
