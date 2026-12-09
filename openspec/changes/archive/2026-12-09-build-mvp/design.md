# Design

## Context

Xem `proposal.md` phần Why. Cột Technical đã được chốt là kiến trúc mục tiêu, nên thiết kế này
bám theo nó và chỉ bàn ở những chỗ còn phải chọn. Dự án bắt đầu từ thư mục trống.

Hai ràng buộc đến từ phía nhóm. Nhóm nhỏ và còn làm nghiên cứu song song, nên thứ tự làm phải
cho ra hệ chạy được từ sớm thay vì chờ đủ 28 nhóm chức năng. Ba nhóm `f-eco/*` còn phụ thuộc
tài liệu bên F-Eco mà nhóm chưa có.

## Goals / Non-Goals

**Goals:**

- Một tầng phân quyền duy nhất mà mọi đường vào dữ liệu đều đi qua, để không phải kiểm lại quyền
  ở từng tính năng.
- Một tầng truy xuất duy nhất dùng chung cho tìm kiếm và hỏi đáp.
- Một lớp che định danh duy nhất mà cả ba tính năng AI bắt buộc đi qua.
- Mỗi scenario trong spec có một bài kiểm tự động tương ứng.

**Non-Goals:**

- Không thiết kế cho quy mô nhiều nghìn người dùng đồng thời. Mốc nhắm tới là vài chục người
  trong một không gian, vài nghìn trang.
- Không chạy nhiều vùng địa lý, không nhiều cụm máy chủ.
- Không thiết kế phần giao diện chi tiết ở tài liệu này.

## Decisions

### Server viết bằng Rust với axum, dữ liệu trong PostgreSQL

Theo cột Technical. Lý do giữ nguyên lựa chọn đó: cùng ngôn ngữ với `yrs` nên phần CRDT phía
server không phải vượt ranh giới ngôn ngữ, và một tiến trình duy nhất phục vụ được cả API, tệp
tĩnh và WebSocket.

Đã cân nhắc: Python FastAPI, viết nhanh hơn và nhóm đã quen từ phần nghiên cứu, nhưng khi tới
phần CRDT sẽ phải gọi sang Rust hoặc đổi cách đồng bộ, nên sẽ phải trả giá muộn hơn.

### Một hàm kiểm quyền, mọi đường đều gọi

Quyền của một người trên một trang được tính bằng cách đi từ trang đó lên gốc, lấy phân quyền
gần nhất; trang đặt quyền riêng thì dừng thừa hưởng. Hàm này là đường duy nhất để trả lời "người
này có được đọc hay ghi trang kia không", và API, WebSocket, tìm kiếm, hỏi đáp, xuất file,
thông báo và webhook đều phải gọi nó.

Đã cân nhắc: để mỗi tính năng tự kiểm quyền, nhanh hơn lúc đầu nhưng mỗi tính năng mới lại là
một chỗ có thể rò, và spec đã yêu cầu trang bị giới hạn không lọt qua bất kỳ đường nào.

### Đồng bộ theo CRDT cho nội dung trang, theo thao tác cho phần còn lại

Nội dung khối văn bản dùng CRDT (`Yjs` ở trình duyệt, `yrs` ở server) vì nhiều người gõ cùng một
đoạn là chuyện thường. Dữ liệu có cấu trúc như giá trị cột, quyền, cấu hình chế độ xem thì đồng
bộ theo thao tác có kiểm tra ở server, vì chúng cần được kiểm hợp lệ và kiểm quyền chứ không chỉ
cần hội tụ.

Đã cân nhắc: dùng CRDT cho tất cả, nhưng khi đó server khó từ chối một thay đổi sai kiểu hoặc
vượt quyền, mà spec `databases/tables` và `collaboration/workspaces-permissions` đều đòi điều đó.

### Tầng truy xuất: đợt này làm khớp từ khóa, nhưng định hình sẵn giao diện

Đợt MVP chỉ có khớp từ khóa: BM25 với bộ tách từ tự viết, bỏ dấu và giữ thêm trường có dấu để
ưu tiên khớp đúng dấu, lập chỉ mục thêm bigram âm tiết để cụm từ liền nhau xếp trên cụm rải
rác. Nhưng tầng truy xuất được viết sau một giao diện nhận nhiều nguồn tín hiệu ngay từ đầu,
để đợt Beta chồng khớp ngữ nghĩa và đồ thị liên kết lên mà không phải viết lại chỗ gọi.

Lọc quyền áp trước khi truy xuất, không lọc sau. Lọc sau làm số đếm kết quả rò rỉ sự tồn tại
của trang bị giới hạn, điều mà spec `search-data/vietnamese-search` cấm.

### PII Shield nhiều lớp, dừng hẳn khi hỏng

Thứ tự xử lý: chuẩn hóa văn bản về dạng đối chiếu và giữ ánh xạ vị trí về bản gốc, rồi khớp mẫu
cho các định danh có cấu trúc (căn cước, mã số thuế, bảo hiểm xã hội, số điện thoại, biển số),
rồi bộ nhận dạng có sẵn cho thư điện tử và tên người, cuối cùng một mô hình nhỏ chạy tại chỗ chỉ
xử lý những đoạn các lớp trước không chắc. Bảng ánh xạ chỗ giữ nằm trong bộ nhớ phiên.

Khi bất kỳ lớp nào lỗi thì dừng cả yêu cầu, không gửi gì đi. Lý do: che sót một lần là lộ dữ
liệu thật, còn báo lỗi chỉ làm phiền người dùng.

Mô hình nhỏ chạy tại chỗ chứ không gọi dịch vụ ngoài, vì gọi ra ngoài để quyết định cái gì cần
che thì chính lần gọi đó đã mang dữ liệu chưa che ra khỏi hệ thống.

### Mỗi scenario là một bài kiểm tự động

Mỗi `#### Scenario:` trong spec phải có một bài kiểm tự động, đặt tên dẫn chiếu tới capability và
tên scenario. Bốn nhóm scenario phải có bài kiểm ở mức tích hợp thật, không được giả lập: phân
quyền, che định danh, hội tụ CRDT, và chặn truy cập mạng nội bộ khi nhúng liên kết.

Lý do bốn nhóm đó không được giả lập: chúng là những chỗ mà lỗi không hiện ra khi dùng tay, chỉ
hiện ra khi đã lộ dữ liệu.

### Tiêu chuẩn kiểm thử, CI/CD và Red-Teaming trước khi lên production

Mọi đợt phát triển và phát hành đều phải qua đủ bốn tầng kiểm chứng với ngưỡng đạt tường minh,
chạy tự động qua `tools/verify/verify.py` và đường ống CI/CD.

| Tầng kiểm thử | Tiêu chí đạt | Phạm vi và bằng chứng |
|---|---|---|
| Functional Testing | 100% bài kiểm đơn vị và tích hợp xanh trên PostgreSQL thật; `scenario-coverage` đạt 219/219 (`--allow-missing 0` khi phát hành); `ai/pii-shield` lọt `0.00%` và khôi phục nguyên văn `100%`. | `cargo test --workspace`, `tools/scenario-coverage/check.py`, `pii-shield-report`. |
| UI/UX Testing | 0 lỗi console hoặc lỗi mạng ở trình duyệt thật; không tràn ngang ở desktop và di động; hiển thị đúng UTF-8 tiếng Việt; với bản soạn thảo web, bộ gõ Telex/VNI và kéo thả không vỡ. | Kiểm thử trình duyệt thật trên `server` đang chạy, lưu kết quả và ảnh chụp. |
| System Testing | Chu trình `migrate up`, chạy binary `server`, `/api/health` trả `200` (`connected`), trang tĩnh `200`, độ trễ P95 của `pii-shield` dưới 5 ms ở release, và khôi phục sao lưu đủ dữ liệu. | `tools/verify/verify.py`, kiểm thử phân quyền xuyên suốt và bắt lưu lượng ra ngoài. |
| Red-Teaming tiền production | 0 lỗi Nghiêm trọng/Cao còn mở; 0 byte định danh thô lọt qua tấn công ký tự ẩn, NFD/NFC, biến dạng hay tiêm lệnh; chặn đủ IDOR, SSRF, Zip-Slip và giả mạo webhook. | Bộ kiểm thử đối kháng `red_team` và báo cáo rà soát trước khi mở cho người dùng. |

Cổng CI chạy bắt buộc trên mọi pull request và lần đẩy lên `main`: `cargo test --workspace`,
`cargo clippy --workspace --all-targets -- -D warnings`, `tools/scenario-coverage/check.py`
(mức trần chỉ giảm không tăng), `openspec validate --strict`, kiểm thử hệ thống và bộ kiểm
trình duyệt khi phần web có mặt. Cổng CD chỉ phát hành từ nhánh `main` xanh toàn phần, chạy
thử di trú và kiểm tra sống trên môi trường tiền production, rồi mới mở production sau khi hoàn
tất đợt Red-Teaming.

## Risks / Trade-offs

- **Nhóm chưa từng viết Rust trong dự án nào** → Đợt đầu làm phần nhỏ và không có CRDT, để học
  trên phần dễ sửa. Nếu sau đợt 2 tốc độ vẫn quá chậm thì xem lại lựa chọn ngôn ngữ, lúc đó đổi
  còn rẻ.
- **Mô hình nhỏ chạy tại chỗ cho PII Shield ăn tài nguyên và làm chậm mọi lần gọi AI** → Chỉ cho
  nó xử lý đoạn mà các lớp trước không chắc; đo độ trễ nó thêm vào như một tiêu chí nghiệm thu
  của `ai/pii-shield`.
- **PageRank cá nhân hóa tính trên đồ thị đã lọc quyền, nên mỗi người một đồ thị** → Giới hạn số
  vòng lặp và chỉ tính trên các trang ứng viên thay vì cả không gian; nếu vẫn chậm thì bỏ tín
  hiệu này trước, vì nó chỉ là một trong ba nguồn.
- **Ba capability F-Eco phụ thuộc tài liệu bên ngoài chưa có** → Xếp xuống cuối, và giữ phần đăng
  nhập sau một ranh giới rõ để thay cách đăng nhập mà không đụng phần còn lại.

## Migration Plan

Không có dữ liệu cũ phải mang sang. Mỗi đợt trong `tasks.md` triển khai được độc lập. Khi một đợt hỏng thì quay về bản phát hành
trước đó; vì dữ liệu nằm trong PostgreSQL nên mỗi lần đổi lược đồ phải kèm đường lùi, và phải
thử khôi phục từ bản sao lưu trước khi mở cho người dùng thật.

## Open Questions

- Số người dùng đồng thời tối đa cần phục vụ. Chưa trả lời được thì vẫn làm được tới hết đợt
  tính năng, nhưng cần biết trước khi chọn nơi chạy thật.
- Nơi chạy bản thật: cần máy chủ chạy được tiến trình thường trực và PostgreSQL.
- F-Eco có hỗ trợ OIDC hay không, và tài liệu tích hợp F-Launcher cùng API trung tâm thông báo.
  Ba capability `f-eco/*` không nghiệm thu được cho tới khi có các tài liệu này.
