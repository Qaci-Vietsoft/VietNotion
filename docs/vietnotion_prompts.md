# Prompt giao việc VietNotion

Chạy prompt 0 trước. Merge vào main xong mới tạo worktree cho 1 đến 4, base origin/main.

## 0. split, chạy một mình và merge xong mới làm các prompt sau

```
Tách vietnotion-app/app.js thành js/core.js (dữ liệu, lưu, cây trang, tìm kiếm, xuất nhập, hàm dùng chung), js/editor.js, js/board.js, js/progress.js, js/canvas.js. Tách style.css thành css/ theo cùng cách chia. Dùng thẻ script thường vì app phải chạy được khi mở bằng file://. Chỉ di chuyển mã, không đổi hành vi, không thêm tính năng. Cập nhật README.

Bối cảnh: VietNotion là app ghi chú và quản lý việc, chạy thuần HTML, CSS, JavaScript trong vietnotion-app/, mở index.html là dùng, dữ liệu lưu trong localStorage. Đọc vietnotion-app/README.md và mã trước khi sửa. Thiết kế dài hạn ở vietnotion_technical.md, chỉ để tham khảo.

Phạm vi: chỉ sửa các file trong vietnotion-app/. Cần đổi file khác thì dừng và hỏi tôi.

Quy tắc:
1. Dữ liệu cũ trong localStorage và file JSON đã xuất vẫn phải mở được.
2. Chữ do người dùng nhập chỉ đưa vào bằng textContent hoặc value, không dùng innerHTML.
3. Gõ tiếng Việt Telex và VNI không được mất dấu hay nhảy con trỏ.
4. Giao diện nền trắng, ít màu, giống phong cách đang có.
5. Không thêm thư viện hay bước build. Không chép mã hoặc giao diện của Notion, Trello, Canva.
6. Không đọc hay sửa pii-obfuscation/.

Khi xong: thử thật trên trình duyệt, báo rõ đã thử gì và chưa thử gì. Commit trên nhánh này, không push main, không tự merge.
```

## 1. editor

```
Bạn phụ trách soạn thảo khối. Làm theo thứ tự, mỗi việc một commit:
a. Khối trích dẫn, khối code, khối đường kẻ ngang.
b. Gõ [[ để chèn liên kết sang trang khác. Liên kết lưu theo id trang. Cuối trang hiện danh sách trang đang trỏ tới nó.
c. Lưu trang thành mẫu và tạo trang mới từ mẫu.

Bối cảnh: VietNotion là app ghi chú và quản lý việc, chạy thuần HTML, CSS, JavaScript trong vietnotion-app/, mở index.html là dùng, dữ liệu lưu trong localStorage. Đọc vietnotion-app/README.md và mã trước khi sửa. Thiết kế dài hạn ở vietnotion_technical.md, chỉ để tham khảo.

Phạm vi: chỉ sửa js/editor.js và css/editor.css. Cần đổi file khác thì dừng và hỏi tôi.

Quy tắc:
1. Dữ liệu cũ trong localStorage và file JSON đã xuất vẫn phải mở được.
2. Chữ do người dùng nhập chỉ đưa vào bằng textContent hoặc value, không dùng innerHTML.
3. Gõ tiếng Việt Telex và VNI không được mất dấu hay nhảy con trỏ.
4. Giao diện nền trắng, ít màu, giống phong cách đang có.
5. Không thêm thư viện hay bước build. Không chép mã hoặc giao diện của Notion, Trello, Canva.
6. Không đọc hay sửa pii-obfuscation/.

Khi xong: thử thật trên trình duyệt, báo rõ đã thử gì và chưa thử gì. Commit trên nhánh này, không push main, không tự merge.
```

## 2. board

```
Bạn phụ trách bảng việc. Làm theo thứ tự, mỗi việc một commit:
a. Nhãn màu cho thẻ.
b. Lọc theo người làm, nhãn và hạn.
c. Xem cùng dữ liệu dạng danh sách có sắp xếp theo hạn và mức ưu tiên. Sắp tên đúng thứ tự chữ cái tiếng Việt.

Bối cảnh: VietNotion là app ghi chú và quản lý việc, chạy thuần HTML, CSS, JavaScript trong vietnotion-app/, mở index.html là dùng, dữ liệu lưu trong localStorage. Đọc vietnotion-app/README.md và mã trước khi sửa. Thiết kế dài hạn ở vietnotion_technical.md, chỉ để tham khảo.

Phạm vi: chỉ sửa js/board.js và css/board.css. Cần đổi file khác thì dừng và hỏi tôi.

Quy tắc:
1. Dữ liệu cũ trong localStorage và file JSON đã xuất vẫn phải mở được.
2. Chữ do người dùng nhập chỉ đưa vào bằng textContent hoặc value, không dùng innerHTML.
3. Gõ tiếng Việt Telex và VNI không được mất dấu hay nhảy con trỏ.
4. Giao diện nền trắng, ít màu, giống phong cách đang có.
5. Không thêm thư viện hay bước build. Không chép mã hoặc giao diện của Notion, Trello, Canva.
6. Không đọc hay sửa pii-obfuscation/.

Khi xong: thử thật trên trình duyệt, báo rõ đã thử gì và chưa thử gì. Commit trên nhánh này, không push main, không tự merge.
```

## 3. progress

```
Bạn phụ trách theo dõi tiến độ. Làm theo thứ tự, mỗi việc một commit:
a. Danh sách việc đến hạn trong 7 ngày tới.
b. Biểu đồ số việc theo cột và theo người, vẽ bằng HTML hoặc SVG.
c. Trang tổng quan gộp tiến độ của một trang và mọi trang con.
Chưa làm biểu đồ theo thời gian, vì dữ liệu chưa lưu ngày hoàn thành.

Bối cảnh: VietNotion là app ghi chú và quản lý việc, chạy thuần HTML, CSS, JavaScript trong vietnotion-app/, mở index.html là dùng, dữ liệu lưu trong localStorage. Đọc vietnotion-app/README.md và mã trước khi sửa. Thiết kế dài hạn ở vietnotion_technical.md, chỉ để tham khảo.

Phạm vi: chỉ sửa js/progress.js và css/progress.css. Cần đổi file khác thì dừng và hỏi tôi.

Quy tắc:
1. Dữ liệu cũ trong localStorage và file JSON đã xuất vẫn phải mở được.
2. Chữ do người dùng nhập chỉ đưa vào bằng textContent hoặc value, không dùng innerHTML.
3. Gõ tiếng Việt Telex và VNI không được mất dấu hay nhảy con trỏ.
4. Giao diện nền trắng, ít màu, giống phong cách đang có.
5. Không thêm thư viện hay bước build. Không chép mã hoặc giao diện của Notion, Trello, Canva.
6. Không đọc hay sửa pii-obfuscation/.

Khi xong: thử thật trên trình duyệt, báo rõ đã thử gì và chưa thử gì. Commit trên nhánh này, không push main, không tự merge.
```

## 4. canvas

```
Bạn phụ trách bảng vẽ kéo thả. Làm theo thứ tự, mỗi việc một commit:
a. Thêm hình chữ nhật, hình tròn, chữ tự do.
b. Nối hai phần tử bằng đường mũi tên, kéo phần tử thì đường đi theo.
c. Phóng to, thu nhỏ, chọn nhiều phần tử và hoàn tác.

Bối cảnh: VietNotion là app ghi chú và quản lý việc, chạy thuần HTML, CSS, JavaScript trong vietnotion-app/, mở index.html là dùng, dữ liệu lưu trong localStorage. Đọc vietnotion-app/README.md và mã trước khi sửa. Thiết kế dài hạn ở vietnotion_technical.md, chỉ để tham khảo.

Phạm vi: chỉ sửa js/canvas.js và css/canvas.css. Cần đổi file khác thì dừng và hỏi tôi.

Quy tắc:
1. Dữ liệu cũ trong localStorage và file JSON đã xuất vẫn phải mở được.
2. Chữ do người dùng nhập chỉ đưa vào bằng textContent hoặc value, không dùng innerHTML.
3. Gõ tiếng Việt Telex và VNI không được mất dấu hay nhảy con trỏ.
4. Giao diện nền trắng, ít màu, giống phong cách đang có.
5. Không thêm thư viện hay bước build. Không chép mã hoặc giao diện của Notion, Trello, Canva.
6. Không đọc hay sửa pii-obfuscation/.

Khi xong: thử thật trên trình duyệt, báo rõ đã thử gì và chưa thử gì. Commit trên nhánh này, không push main, không tự merge.
```

## 5. server, làm sau khi merge xong 1 đến 4 và không chạy song song

```
Thiết kế phần server và đăng nhập cho VietNotion trong vietnotion-app/. Lượt này chỉ viết thiết kế vào vietnotion-app/docs/server.md, chưa viết mã.
Đọc mã hiện tại và vietnotion_technical.md. Đề xuất: bảng dữ liệu, API, đăng nhập, phân quyền theo trang, cách chuyển dữ liệu từ localStorage lên server, cách đồng bộ khi nhiều người sửa. Chia thành các đợt nhỏ chạy được. Kiểm máy đã có công cụ gì, cần cài gì thì liệt kê và hỏi tôi. Nêu các quyết định cần tôi chọn.
Không đọc hay sửa pii-obfuscation/. Commit trên nhánh này, không push main.
```
