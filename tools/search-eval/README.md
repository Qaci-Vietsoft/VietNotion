# Bộ câu hỏi đo chất lượng tìm kiếm

`cau_hoi.tsv` là bộ câu hỏi chuẩn để đo tìm kiếm có trúng không. Mỗi dòng có ba cột, cách nhau bằng phím Tab:

| Cột | Ý nghĩa |
|---|---|
| `cau_hoi` | Câu người dùng gõ vào ô tìm kiếm |
| `trang_dung` | Tiêu đề trang đúng, viết y hệt tiêu đề (kể cả biểu tượng). Nhiều trang đúng thì cách nhau bằng ` \| ` |
| `loai` | `dung-tu`: dùng đúng chữ trong trang · `khong-dau`: gõ không dấu · `cau-hoi`: hỏi tự nhiên · `dien-dat-khac`: nói ý đó bằng chữ khác, trang không có chữ ấy |

Dữ liệu để đo là trang mẫu demo (`tools/demo/seed.sql`) cộng 45 mẫu trang (`tools/demo/templates.sql`), tất cả trong không gian đầu tiên, khoảng 58 trang.

## Chạy

Cần PostgreSQL và biến `DATABASE_URL` như các bài kiểm khác của máy chủ:

```sh
cd vietnotion
cargo test -p vietnotion-server --test search_quality -- --nocapture
```

Kết quả in ra Recall@5 (trang đúng có nằm trong 5 kết quả đầu không) và MRR (trang đúng đứng ở hạng mấy, hạng 1 được 1 điểm, hạng 2 được 0,5…) theo từng loại câu, kèm danh sách câu chưa tìm trúng. Bài kiểm chạy trong CI cùng các bài khác. Nó báo lỗi khi tiêu đề trang đúng không có trong dữ liệu, hoặc khi điểm tụt dưới mức sàn ghi trong `vietnotion/crates/server/tests/search_quality.rs`.

## Thêm câu hỏi

Thêm một dòng vào `cau_hoi.tsv`, chạy lại lệnh trên. Câu `dien-dat-khac` nên tránh dùng chữ có sẵn trong trang đúng: đó là loại tìm theo từ khóa không làm được và tìm theo nghĩa (T13) phải làm được.

## Kết quả lúc lập (18/12/2026, tìm theo từ khóa)

| Loại | Số câu | Recall@5 | MRR |
|---|---|---|---|
| cau-hoi | 15 | 1,000 | 0,900 |
| dien-dat-khac | 20 | 0,750 | 0,625 |
| dung-tu | 30 | 1,000 | 0,975 |
| khong-dau | 9 | 1,000 | 1,000 |
| Tổng | 74 | 0,932 | 0,868 |
