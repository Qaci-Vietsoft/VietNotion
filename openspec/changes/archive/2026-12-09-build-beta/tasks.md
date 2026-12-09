# Tasks

Mỗi `#### Scenario:` trong `specs/` phải có một bài kiểm tự động mang tên dẫn chiếu tới
capability và scenario đó. Nhóm cuối chỉ dành cho kiểm tích hợp toàn hệ, không phải chỗ dồn
test của các nhóm trước.

Đợt Beta. Chồng lên bản nền do `build-mvp` để lại; không bắt đầu khi `build-mvp` chưa lưu trữ.


## 1. Chế độ xem lịch, thư viện và dòng thời gian

- [ ] 1.1 Làm chế độ xem lịch, thư viện và dòng thời gian trên cùng nguồn dữ liệu, kiểm bằng test thêm hàng ở chế độ lịch thì thấy ở mọi chế độ khác
- [ ] 1.2 Bắt dòng thời gian đòi đủ trường ngày đầu và ngày cuối, kiểm bằng test bảng thiếu trường thì chưa hiện được
- [ ] 1.3 Làm kéo thả trên lịch và dòng thời gian ghi vào dữ liệu, kiểm bằng test kéo sang ngày khác và test kéo dài thanh đổi ngày cuối


## 2. Quan hệ, cột tổng hợp và công thức

- [ ] 2.1 Làm quan hệ hai chiều giữa các bảng, kiểm bằng test thêm bỏ liên kết cập nhật cả hai phía
- [ ] 2.2 Làm cột tổng hợp và cột công thức, kiểm bằng test tính lại khi nguồn đổi và test công thức sai kiểu bị từ chối
- [ ] 2.3 Phát hiện tham chiếu vòng kể cả qua nhiều bảng, kiểm bằng test hai cột tham chiếu lẫn nhau và test vòng qua ba bảng


## 3. Tự động hóa

- [ ] 3.1 Dựng tiến trình nền chạy quy tắc tự động đúng một lần cho mỗi sự kiện, kiểm bằng test khởi động lại giữa chừng và test hai tiến trình cùng chạy
- [ ] 3.2 Làm thử lại, giới hạn độ sâu gọi lẫn nhau và nhật ký, kiểm bằng test hai quy tắc kích hoạt lẫn nhau bị dừng
- [ ] 3.3 Chạy hành động quy tắc theo quyền người tạo, kiểm bằng test người tạo mất quyền thì hành động bị từ chối


## 4. Khớp ngữ nghĩa và đồ thị liên kết

- [ ] 4.1 Dựng chỉ mục vector và gộp hai danh sách bằng RRF, kiểm bằng test truy vấn khác chữ cùng ý và test mã lỗi hiếm
- [ ] 4.2 Thêm rerank top-k, kiểm bằng đo Recall@k và nDCG trên bộ truy vấn có dấu và không dấu, có và không có rerank
- [ ] 4.3 Làm PageRank cá nhân hóa trên đồ thị liên kết đã lọc quyền, kiểm bằng test trang ngoài quyền không nâng hạng và đo ảnh hưởng tới nDCG
- [ ] 4.4 Mở tầng truy xuất thành giao diện dùng chung cho hỏi đáp, kiểm bằng test cùng truy vấn qua hai đường cho cùng tập tài liệu được phép


## 5. API và webhook

- [ ] 5.1 Làm REST API có token giới hạn quyền, thu hồi và giới hạn số lượt gọi, kiểm bằng test cho từng scenario của `search-data/public-api`
- [ ] 5.2 Công bố tài liệu API máy đọc được, kiểm bằng sinh mã khách từ tài liệu rồi gọi được mọi đường dẫn
- [ ] 5.3 Làm webhook có chữ ký và gửi lại khi lỗi, kiểm bằng test bên nhận kiểm chữ ký và test nội dung bị sửa thì chữ ký không khớp


## 6. Hỏi đáp toàn không gian và tự điền cột

- [ ] 6.1 Làm hỏi đáp có lọc quyền trước khi lấy ngữ cảnh, kiểm bằng test đáp án chỉ nằm trong trang bị giới hạn thì trả lời là không tìm thấy
- [ ] 6.2 Làm trích dẫn nguồn theo khối, kiểm bằng test bấm trích dẫn mở đúng trang và đúng khối
- [ ] 6.3 Làm tự điền cột có ép kiểu và không đè ô người đã sửa, kiểm bằng test giá trị ngoài danh sách bị bỏ và test ô người nhập giữ nguyên


## 7. Chia sẻ công khai

- [ ] 7.1 Làm liên kết công khai chỉ đọc có dấu hiệu ngẫu nhiên, kiểm bằng test người chưa đăng nhập đọc được nhưng mọi thao tác sửa bị từ chối
- [ ] 7.2 Giới hạn phạm vi chia sẻ đúng cây được chọn, kiểm bằng test liên kết tới trang riêng tư không mở được và không lộ tiêu đề
- [ ] 7.3 Làm mật khẩu, hạn dùng và thu hồi có hiệu lực ngay, kiểm bằng test cho từng scenario của `collaboration/public-sharing`
- [ ] 7.4 Mặc định yêu cầu không lập chỉ mục, kiểm bằng test phản hồi có kèm yêu cầu đó khi người chủ không đổi gì
- [ ] 7.5 Cảnh báo khi trang chứa định danh cá nhân trước khi tạo liên kết, kiểm bằng test trang có số căn cước thì phải xác nhận mới tạo được


## 8. Sơ đồ Mermaid và PlantUML

- [ ] 8.1 Dựng khối Mermaid chạy trên máy người dùng, kiểm bằng bắt lưu lượng xác nhận nội dung sơ đồ không ra ngoài
- [ ] 8.2 Chốt bản PlantUML và giấy phép dùng được, ghi vào tài liệu sản phẩm, kiểm bằng bước kiểm giấy phép trong CI
- [ ] 8.3 Chạy PlantUML ở tiến trình riêng có hạn thời gian và tắt được, kiểm bằng ép một sơ đồ quá hạn mà máy chủ chính không hề hấn


## 9. Chế độ đọc

- [ ] 9.1 Dựng chế độ đọc ẩn thanh bên và thanh công cụ, chặn mọi thay đổi nội dung, kiểm bằng gõ phím mà trang không đổi
- [ ] 9.2 Cho chỉnh cỡ chữ, bề rộng cột và giãn dòng, nhớ lựa chọn theo người dùng, kiểm bằng mở trang khác vẫn đúng cỡ đã chọn
- [ ] 9.3 Kiểm dấu tiếng Việt ở mọi cỡ chữ cho chọn, kiểm bằng chụp màn hình dòng chữ nhiều dấu chồng ở cỡ nhỏ nhất


## 10. Cổng MCP

- [ ] 10.1 Dựng cổng MCP công bố công cụ tìm, đọc, tạo và sửa trang kèm mô tả tham số
- [ ] 10.2 Nối cổng vào đúng hàm kiểm quyền dùng chung, kiểm bằng tác tử xin trang ngoài quyền thì bị từ chối
- [ ] 10.3 Làm cấp phép thu hồi được, kiểm bằng thu hồi xong lời gọi kế tiếp bị chặn
- [ ] 10.4 Giới hạn nhịp gọi và ghi nhật ký mọi lời ghi, kiểm bằng đọc lại nhật ký thấy đủ thời điểm và trang bị tác động


## 11. Nối với VietCalendar

- [ ] 11.1 Chèn khối thông tin cuộc họp lấy từ VietCalendar, kiểm bằng xin một cuộc họp không được mời thì bị từ chối
- [ ] 11.2 Đặt hạn thời gian khi gọi VietCalendar, kiểm bằng ngắt VietCalendar mà trang vẫn soạn thảo bình thường


## 12. Nghiệm thu đợt Beta

- [ ] 12.1 Rà soát mọi scenario của đợt Beta có bài kiểm tương ứng, kiểm bằng script đối chiếu fail khi thiếu
- [ ] 12.2 Chạy lại kiểm phân quyền xuyên suốt sau khi thêm hỏi đáp, API và chia sẻ công khai, kiểm bằng một người không có quyền thử đủ mọi đường mới
- [ ] 12.3 Đo lại chất lượng tìm kiếm sau khi thêm vector và đồ thị, kiểm bằng Recall@k và nDCG so với mốc đợt MVP
- [ ] 12.4 Chạy Red-Teaming cho các đường mới mở (API, webhook, cổng MCP, liên kết công khai), đạt 0 lỗi Nghiêm trọng và Cao
