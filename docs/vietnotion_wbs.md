# VietNotion — Kế hoạch kỹ thuật và phân rã công việc (WBS)

Lập ngày 13/12/2026 trên repo thật (nhánh `main`, kèm phần đang làm chưa commit). Người phụ trách:
AnhPT140 — một người cho cả ứng dụng, theo bảng tiến độ mục 8 (52 công, 07/12 → 31/12/2026).

Quy ước trong tài liệu:

- **[Đã kiểm]** — xác nhận bằng đọc mã, chạy bài kiểm, hoặc bấm thử trong trình duyệt thật.
- **[Giả định]** — chưa kiểm, cần xác nhận.
- **[Đề xuất]** — ý kiến của người lập kế hoạch, cần mentor quyết.

Ước lượng tính bằng **công** (một người, một ngày làm việc). Không đặt hạn mới; mốc thời gian lấy từ
bảng tiến độ đang có.

---

## 1. Tóm tắt

- **Tiến độ thật ≈ 56% theo giao diện bấm được** trên 25 dòng FR gốc (14,5/25). Máy chủ đã làm
  khoảng 70%. Bảng tiến độ ghi 60% tổng — gần đúng, nhưng phân bố giữa các dòng lệch (mục 2.3).
- **Còn 32,5 công cho phần MVP** theo ước lượng kỹ thuật (mục 5.1), trong khi từ 14/12 đến 31/12 có
  14 ngày làm việc (18 nếu làm cả cuối tuần). Bảng tiến độ ước phần còn lại là ~21 công — thấp hơn vì coi cơ sở dữ liệu,
  offline và cùng sửa là "đã xong 50%" khi thực ra mới có máy chủ.
- **Rủi ro kiến trúc số một — [Đã kiểm]:** nội dung trang hiện được ghi bằng ba đường tách rời: REST
  (`page_blocks`, có kiểu khối), cùng sửa thời gian thực (`page_crdt_docs`, một chuỗi chữ phẳng,
  mất kiểu khối và thuộc tính), và offline (`UPDATE page_blocks` theo người ghi sau thắng). Tài liệu
  CRDT không bao giờ ghi ngược về `page_blocks`, nên sau lần sửa thời gian thực đầu tiên, tìm kiếm,
  hỏi đáp AI và xuất tệp đọc một nội dung khác với người đang sửa. Phải thống nhất mô hình đồng bộ
  **trước** khi làm giao diện cùng sửa và offline.
- **Cần mentor quyết trước 16/12 — [Đề xuất]:** kể cả khi dời cùng sửa có con trỏ và offline ghi được
  sang Beta (thay bằng phần tối thiểu: hiện ai đang xem trang, đọc offline) thì vẫn còn 23,5 công.
  Chỉ làm việc P0 (17 công) mới vừa — và chỉ vừa nếu tính cả cuối tuần. Nói cách khác: **không cắt
  phạm vi thì MVP không xong trước 31/12**; cần mentor chọn cắt gì.

---

## 2. Đánh giá hiện trạng

### 2.1 Mã nguồn — [Đã kiểm]

| Thành phần | Quy mô | Ghi chú |
|---|---|---|
| `crates/server` (Rust, Axum) | 11.398 dòng | `pages/` 3.541, `search_data/` 2.342, `collab/` 1.509, `databases*` 1.947 |
| `crates/pii-shield` | 1.722 dòng | Che định danh: regex/Aho-Corasick + mô hình nhỏ cho đoạn không chắc |
| `crates/llm-gateway` | 540 dòng | Cửa duy nhất tới mô hình; **trình biên dịch** cấm gọi mô hình khi chưa che PII |
| `crates/search` | 516 dòng | BM25 + bigram âm tiết, bộ lọc quyền cắm vào trước khi chấm điểm |
| `crates/vn-text` | 420 dòng | Chuẩn hoá tiếng Việt, bỏ dấu, dùng chung cho máy chủ và mô hình giả |
| `web/` (React, BlockNote) | ~3.900 dòng | Trình soạn thảo khối, thanh bên, khung chat AI, các hộp thoại |
| PostgreSQL | 10 migration | Hàm SQL `effective_role` là hàm kiểm quyền dùng chung |

Kiểm chứng tự động: `tools/verify/verify.py --ci` đạt 9/9 hạng mục; 300 bài kiểm Rust, 46 bài kiểm
giao diện; phủ 169/274 tình huống đặc tả (mức trần đang chấp nhận: thiếu 105).

### 2.2 Những thứ dùng chung đã có, không làm lại

- **Một hàm kiểm quyền:** `effective_role(page, user)` ở SQL, `authorize()` ở Rust. Tìm kiếm, hỏi đáp,
  xuất, liên kết ngược đều đi qua nó; bài kiểm `app_registers_data_routes_only_through_the_shared_dispatcher`
  chặn router mới đi tắt.
- **Một tầng truy xuất:** `search_data::retrieval::retrieve()` — ô tìm kiếm và khung chat AI dùng chung.
- **Một cửa ra mô hình:** `Gateway::send` → `SealedPrompt` chỉ tạo được sau khi che PII.
- **Một mô hình nội dung:** mỗi khối là một dòng Markdown nhẹ trong `page_blocks.content` + `props`
  (JSON). Đây là dạng gốc mentor yêu cầu; tìm kiếm chạy trên chính nó.
- **Bảng dữ liệu** (`db_tables/columns/rows/cells/views`) có lọc, sắp theo tiếng Việt, nhóm, Kanban ở
  máy chủ — dùng lại cho quản lý công việc (NOT-19.1), không dựng hệ thống việc riêng.
- **Hàng đợi thông báo** `notification_outbox` (`collab/notify.rs`) — dùng lại cho nhắc tên, giao việc.

### 2.3 Trạng thái từng dòng FR — so với bảng tiến độ

| Mục tiến độ | FR | Bảng ghi | Kiểm thực tế | Ghi chú |
|---|---|---|---|---|
| 8.2 Cấu trúc | NOT-01.1 | 100% | **Xong** [Đã kiểm] | |
| 8.3 Soạn | NOT-02.1 | 100% | **Xong** [Đã kiểm] | |
| 8.4 Home | NOT-03.1 | 100% | **Xong** [Đã kiểm] | |
| 8.5 Insert (OneNote) | NOT-04.1 | 100% | **Thiếu nhúng nội dung ngoài** | Máy chủ có `/api/pages/:page/embeds`, giao diện chưa gọi |
| 8.6 Insert | NOT-05.1–05.3, 06.1 | 50% | **Xong phần MVP** | 05.4 ghi âm là GA; khối viết tay chưa có chú thích để tìm |
| 8.7 Cơ sở dữ liệu | NOT-07.1 | 50% | **Chỉ máy chủ** | Giao diện 0% — việc lớn nhất còn lại |
| 8.8 Liên kết | NOT-08.1 | 50% | **Xong phần MVP** | Nhúng vào VietMail là GA |
| 8.9 Mẫu | NOT-09.1 | 50% | **Xong** [Đã kiểm 13/12] | 11 mẫu, thư viện dạng thẻ |
| 8.10 Share | NOT-11.1–11.3 | 50% | **Quyền xong; cùng sửa, bình luận chưa** | Xem rủi ro kiến trúc mục 1 |
| 8.11 History | NOT-12.1 | 50% | **Xong** [Đã kiểm] | Đề nghị nâng lên 100% |
| 8.12 Search | NOT-13.1 | 50% | **Xong phần MVP** | Nội dung bảng dữ liệu chưa vào chỉ mục |
| 8.13 Import/Export | NOT-14.1 | 100% | **Thiếu xuất toàn bộ không gian** | Đề nghị hạ về ~85% |
| 8.14 Offline | NOT-15.1 | 50% | **Chỉ máy chủ, và mô hình đồng bộ phải làm lại** | |
| 8.15 Copilot | NOT-17.1 | 50% | **MVP xong; hỏi đáp toàn không gian (Beta) đã có** | Trích dẫn mới theo trang, đặc tả đòi theo khối; mô hình là bản giả |

Không có mục tiến độ: NOT-10.1 chế độ đọc (Beta), 11.3 xuất bản (Beta), 16.1 web clipper (GA), 18.1
API/MCP (Beta), và sáu dòng thêm ngày 12/12 (NOT-19.1 công việc, 20.1–20.4 quản trị, 21.1 phê duyệt).

### 2.4 Mâu thuẫn và nợ kỹ thuật phát hiện được

| # | Vấn đề | Mức | Bằng chứng |
|---|---|---|---|
| K1 | Ba đường ghi nội dung, mô hình CRDT phẳng mất kiểu khối, không ghi ngược `page_blocks` | **Rất cao** | `collab/doc.rs` (`BODY` là một `Text`, `open()` nạp một lần), `pageSync.ts` (REST), `search_data/offline.rs` (UPDATE trực tiếp) |
| K2 | Nhận xét neo bằng `StickyIndex` trên chuỗi phẳng — sẽ vỡ khi đổi mô hình CRDT | Cao | `collab/doc.rs` dòng 5 |
| K3 | Chỉ có `DevAuthProvider` (đăng nhập bằng tên, không mật khẩu) | Cao — chặn mọi bản triển khai | `auth.rs` |
| K4 | Mô hình ngôn ngữ thật chưa cắm (`RealModelProvider` là `unimplemented!`) | Vừa | `llm-gateway/src/provider.rs` |
| K5 | Đặc tả hỏi đáp đòi trích dẫn theo khối; hiện theo trang | Vừa | `openspec/specs/ai/workspace-qa`, `server/src/assistant.rs` |
| K6 | Đường thêm thành viên nhận định danh thô `dev:<tên>` | Thấp | `data.rs` `AddMember` |
| K7 | Thanh bên chưa biết vai trò theo trang: người chỉ xem vẫn thấy nút thêm trang con, bỏ thùng rác | Thấp | `Sidebar.tsx` |
| K8 | Không có Dockerfile; build Rust trên máy phát triển phải ép `SDKROOT` cũ hơn | Vừa | repo; Command Line Tools 26.6 lệch SDK 27 |
| K9 | Bảy bài kiểm hỏi đáp chưa đặt tên theo khóa tình huống, nên công cụ đếm phủ không ghi nhận | Thấp | `tests/assistant_chat.rs` |

---

## 3. Phân rã module

Chia theo **miền nghiệp vụ** (domain), không theo tầng frontend/backend: mỗi module sở hữu dữ liệu,
API và giao diện của mình. Với một người làm, module là đơn vị để sắp thứ tự và giữ ranh giới; khi
thêm người, module là đơn vị giao việc.

| Module | Trách nhiệm | FR | Dữ liệu sở hữu | Giao diện công khai | Phụ thuộc | Độ khó |
|---|---|---|---|---|---|---|
| **M1 Không gian & cây trang** | Không gian, cây trang, thùng rác, mẫu, đổi tên | 01.1, 09.1 | `workspaces`, `pages` (cây), `is_template` | `/api/workspaces/*`, `/api/pages/:p/{tree,children,move,title,instantiate}` | M5 | Vừa |
| **M2 Trình soạn thảo & mô hình khối** | Kiểu khối, chuyển đổi Markdown ⇄ khối, chèn (toán, mã, sơ đồ, viết tay, nhúng, tệp), chế độ đọc | 02.1, 03.1, 04.1, 05.1–05.4, 06.1, 10.1 | `page_blocks`, `attachments` | **Hợp đồng nội dung** (mục 7.1), `/api/pages/:p/content` | M5 | Cao |
| **M3 Bảng dữ liệu & công việc** | Kiểu cột, view, lọc/sắp/nhóm, quan hệ, công thức, tự động hoá, giao việc, phê duyệt | 07.1–07.3, 19.1, 21.1 | `db_*` | `/api/databases/*` | M5, M4 (thông báo), M6 (chiếu hàng) | Rất cao |
| **M4 Đồng bộ & cộng tác** | Mô hình đồng bộ duy nhất: cùng sửa, con trỏ, offline, lịch sử, bình luận, nhắc tên, thông báo | 11.1 (cùng sửa), 11.2, 12.1, 15.1 | `page_crdt_docs`, `page_versions`, `page_comments`, `offline_changes`, `notifications` | `/api/pages/:p/collab/*`, `/api/offline/*`, WebSocket | M2, M5 | **Rất cao** |
| **M5 Danh tính & quyền** | Đăng nhập, quyền theo trang, thừa hưởng, chia sẻ, xuất bản công khai, nhật ký kiểm toán, SSO | 11.1 (quyền), 11.3, 20.1, 20.2 | `users`, `sessions`, `workspace_members`, `page_permissions`, `permission_audit_logs` | `effective_role`, `authorize`, `AuthProvider` | — (nền) | Rất cao |
| **M6 Tìm kiếm & dữ liệu ra vào** | Chỉ mục, truy xuất dùng chung, liên kết ngược, nhập, xuất | 08.1, 13.1, 14.1 | chỉ mục trong bộ nhớ, `page_links`, `import_jobs` | `retrieve()`, `/api/workspaces/:w/search`, `/api/pages/:p/export/*` | M5, M2 | Cao |
| **M7 AI & quyền riêng tư** | Che PII, cổng mô hình, viết/tóm tắt/dịch, hỏi đáp có phạm vi, tự điền cột | 17.1 | `ai_suggestions`, `ai_page_edits` | `Gateway::send`, `/api/ai/chat`, `/api/pages/:p/ai/*` | M5, M6 | Rất cao |
| **M8 Nền tảng & tích hợp** | API công khai, webhook, cổng MCP, web clipper, F-Eco (VietMail, VietCalendar) | 16.1, 18.1 (+ phần GA của 04.1, 08.1) | token API, webhook | API công khai có phiên bản | M5, M6 | Cao |
| **M9 Hạ tầng & vận hành** | Đóng gói, triển khai nội bộ, sao lưu, CI, giám sát | 20.3, 20.4 | — | Dockerfile, compose, script sao lưu | M5 (xác thực thật trước khi mở mạng) | Cao |
| **Ngang:** Giao diện chung | Khung ứng dụng, bộ màu, thành phần dùng chung | — | — | `styles.css` biến `--vn-*`, `Panel`, menu | — | Vừa |

Gộp so với gợi ý ban đầu: "Task & Workflow" vào M3 (công việc là bảng dữ liệu), "History" vào M4 (phiên
bản là một sản phẩm phụ của đồng bộ). Tách: "Collaboration" và "Identity" thành hai module vì quyền
được mọi module gọi, còn đồng bộ chỉ M2 và M3 cần.

---

## 4. Đồ thị phụ thuộc

```mermaid
graph TD
  M5["M5 Danh tính & quyền<br/>(effective_role)"]:::done
  C1["Hợp đồng nội dung khối<br/>(Markdown + props)"]:::done
  M1["M1 Không gian & cây trang"]:::done
  M2["M2 Trình soạn thảo"]:::mostly
  SYNC["M4a Mô hình đồng bộ duy nhất<br/>(thống nhất REST · CRDT · offline)"]:::risk
  RT["M4b Cùng sửa + con trỏ"]:::todo
  OFF["M4c Offline ghi được"]:::todo
  CMT["M4d Bình luận · nhắc tên · thông báo"]:::todo
  M3["M3 Bảng dữ liệu (giao diện)"]:::todo
  TASK["NOT-19.1 Giao việc"]:::todo
  M6["M6 Tìm kiếm · truy xuất"]:::done
  PROJ["Chiếu hàng dữ liệu vào chỉ mục"]:::todo
  M7["M7 Hỏi đáp AI có phạm vi"]:::mostly
  PUB["NOT-11.3 Xuất bản công khai"]:::todo
  AUTH["NOT-20.2 Xác thực thật / SSO"]:::todo
  DEP["M9 Đóng gói · triển khai"]:::todo

  M5 --> M1 & M2 & M6 & M3 & CMT
  C1 --> M2 & SYNC & M6 & M7
  M2 --> SYNC
  SYNC ==> RT
  SYNC ==> OFF
  SYNC -.->|neo nhận xét| CMT
  M3 --> TASK
  CMT -.->|thông báo| TASK
  M3 --> PROJ --> M6
  M6 --> M7
  M7 -.->|che PII| PUB
  M5 --> PUB
  AUTH ==> DEP

  classDef done fill:#17271c,stroke:#3f7a50,color:#f0f0f0
  classDef mostly fill:#172338,stroke:#4a6fb0,color:#f0f0f0
  classDef todo fill:#252525,stroke:#666,color:#f0f0f0
  classDef risk fill:#33191a,stroke:#c0504d,color:#f0f0f0
```

Nét đậm `==>` là **phụ thuộc cứng** (không làm trước thì phần sau phải làm lại); nét liền là phụ
thuộc mềm (làm song song được nếu chốt hợp đồng); nét đứt là phụ thuộc tích hợp (chỉ cần khi ghép).

- **Nền phải có trước:** M5 (đã có), hợp đồng nội dung (đã có, cần viết thành đặc tả), **mô hình
  đồng bộ duy nhất M4a (chưa có — nút thắt)**.
- **Làm độc lập được ngay:** giao diện bảng dữ liệu (M3), nhúng nội dung ngoài, chú thích viết tay,
  xuất toàn bộ không gian, trích dẫn theo khối, Dockerfile.
- **Song song được nếu chốt hợp đồng trước:** bình luận (neo theo `block_id` thay vì vị trí ký tự) và
  M4a; chiếu hàng dữ liệu (M6) và giao diện bảng (M3).
- **Đường găng của MVP:** quyết định M4a → làm M4a → cùng sửa + con trỏ → offline. Riêng chuỗi này dài 9,5 công (S-1, S-2, S-3, S-4, O-2)
  và không chia nhỏ được, nên nó quyết định việc có giữ được trong MVP hay không.
- **Không có phụ thuộc vòng** ở mức module. Có một vòng tiềm ẩn ở mức dữ liệu cần tránh: bình luận neo
  vào CRDT trong khi CRDT sắp đổi mô hình (K2) — cắt bằng cách neo theo `block_id`.

---

## 5. Phân rã công việc (WBS)

Mức chi tiết theo tầm nhìn: việc **MVP còn lại** chia tới việc 0,5–3 công; việc **Beta/GA** dừng ở
mức epic, sẽ chia nhỏ khi tới lượt. Người làm mặc định: AnhPT140.

### 5.1 Việc MVP còn lại

| Mã | Module | FR | Việc | Sản phẩm bàn giao | Phụ thuộc | Ưu tiên | Đợt | Công | Độ khó | Tiêu chí nghiệm thu | Kiểm thử |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **S-1** | M4 | 11.1, 15.1 | Ghi quyết định kiến trúc đồng bộ | ADR trong `openspec/changes`: dạng gốc vẫn là `page_blocks`; CRDT theo khối (mảng khối, mỗi khối có `id`, `type`, `content`, `props`); ghi ngược `page_blocks`; offline gửi bản cập nhật CRDT | — | P0 | MVP | 0,5 | Vừa | Mentor duyệt; `openspec validate --strict` qua | — |
| **S-2** | M4 | 11.1 | Đổi tài liệu CRDT sang mô hình theo khối, ghi ngược `page_blocks` | `collab/doc.rs` mới; lưu `page_crdt_docs` **và** cập nhật `page_blocks` khi lưu | S-1 | P0 | MVP | 3 | Rất cao | Sửa qua WebSocket rồi đọc qua REST, tìm kiếm, xuất: cùng nội dung, giữ nguyên `props` | Bài kiểm hai máy khách + REST trên PG thật; giữ 8 tình huống `realtime_editing` |
| S-3 | M4 | 11.1 | Một đường ghi phía web | Khi kênh thời gian thực mở thì tắt tự lưu REST; khi mất kết nối thì lùi về REST | S-2 | P0 | MVP | 1 | Cao | Không có lần lưu nào ghi đè bản của người khác | Bài kiểm giao diện giả lập rớt kết nối |
| S-4 | M4 | 11.1 | Nối BlockNote vào kênh cùng sửa, vẽ con trỏ | Provider WebSocket, con trỏ có tên và màu | S-2, S-3 | P0 | MVP | 2 | Cao | Hai trình duyệt thấy chữ và con trỏ của nhau trong < 1 giây | Kiểm bằng trình duyệt thật hai tab |
| S-5 | M4 | 11.1 | Hiện "ai đang xem trang" | Ảnh đại diện trên thanh trên | — (chỉ cần WebSocket có sẵn) | P1 | MVP | 0,5 | Thấp | Mở trang ở hai tab thấy hai người | Bài kiểm giao diện |
| **C-1** | M4 | 11.2 | Neo nhận xét theo khối | Đổi neo từ vị trí ký tự sang `block_id` + đoạn trích | S-1 (chỉ cần quyết định) | P0 | MVP | 1 | Cao | Nhận xét không trôi khi sửa khối khác | Giữ 8 tình huống `comments_mentions` |
| C-2 | M4 | 11.2 | Khung nhận xét bên phải trang | Thêm, trả lời, đánh dấu đã giải quyết | C-1 | P0 | MVP | 1,5 | Vừa | Người có vai trò "xem" không thêm được (đã có ở máy chủ) | Bài kiểm giao diện |
| C-3 | M4 | 11.2 | Gõ `@` để nhắc tên | Gợi ý từ `/collab/mention-candidates` | C-2 | P0 | MVP | 0,5 | Thấp | Chỉ gợi ý người có quyền xem trang | Bài kiểm giao diện |
| C-4 | M4 | 11.2 | Chuông thông báo | Danh sách, đánh dấu đã đọc, mở đúng chỗ | C-3 | P0 | MVP | 1 | Vừa | Được nhắc tên thì có thông báo | Bài kiểm giao diện |
| **D-1** | M3 | 07.1 | Bảng có kiểu cột | Xem, thêm, sửa hàng; đổi kiểu cột | — | P0 | MVP | 2 | Cao | 5 kiểu cột hiện có sửa được tại chỗ | Bài kiểm giao diện; dùng lại 7 tình huống `tables` |
| D-2 | M3 | 07.1 | Lọc, sắp, nhóm | Thanh công cụ trên bảng | D-1 | P0 | MVP | 1,5 | Vừa | Sắp đúng thứ tự tiếng Việt (máy chủ đã có `COLLATE vn_vietnamese`) | Dùng lại 8 tình huống `filter_sort_group` |
| D-3 | M3 | 07.1 | Xem dạng Kanban | Kéo thẻ giữa cột trạng thái | D-1 | P0 | MVP | 1,5 | Cao | Kéo thẻ đổi giá trị cột Select | Bài kiểm giao diện |
| D-4 | M3 | 07.1 | Chèn bảng dữ liệu vào trang | Lệnh `/Bảng dữ liệu` | D-1 | P1 | MVP | 0,5 | Thấp | Bảng hiện trong trang, đi theo quyền của trang | Bài kiểm giao diện |
| D-5 | M6 | 07.1, 13.1 | Chiếu hàng dữ liệu vào chỉ mục | Mỗi hàng thành một dòng có nhãn cột, gắn `page_id` của trang chứa bảng | D-1 | P1 | MVP | 1,5 | Vừa | Tìm được nội dung trong bảng; hàng của trang bị giới hạn không lọt | Bài kiểm PG thật, có trường hợp ngoài quyền |
| **O-1** | M4 | 15.1 | Offline chỉ đọc | Lưu sẵn trang đã mở (IndexedDB), mở được khi mất mạng, ghi rõ "đang ngoại tuyến" | S-1 | P1 | MVP | 1,5 | Vừa | Tắt mạng vẫn đọc được trang đã mở | Kiểm bằng trình duyệt thật |
| O-2 | M4 | 15.1 | Offline ghi được | Hàng đợi thay đổi, đồng bộ lại bằng bản cập nhật CRDT | S-2, O-1 | P0 nếu giữ trong MVP | MVP / Beta | 3 | Rất cao | Hai người sửa offline rồi nối lại: không mất chữ | Giữ 7 tình huống `offline_sync` |
| **I-1** | M2 | 04.1 | Nhúng nội dung ngoài | Khối nhúng chỉ tải khi bấm | — | P0 | MVP | 1 | Vừa | Không có yêu cầu mạng nào trước khi bấm | Dùng lại 7 tình huống `embeds` |
| I-2 | M2 | 06.1 | Chú thích cho khung viết tay | Ô chú thích; `serialize.ts` dùng chú thích thay câu cố định | — | P1 | MVP | 0,5 | Thấp | Tìm được khung viết tay theo chú thích | Bài kiểm giao diện + tìm kiếm |
| **X-1** | M6 | 14.1 | Xuất toàn bộ không gian | Tệp nén Markdown + tệp đính kèm, theo quyền | — | P0 | MVP | 1,5 | Vừa | Trang ngoài quyền không có trong tệp | Bài kiểm PG thật |
| P-1 | M5 | 11.1 | Thanh bên theo vai trò | Ẩn thêm trang con, bỏ thùng rác khi không đủ quyền (K7) | — | P1 | MVP | 0,5 | Thấp | Người chỉ xem không thấy nút bị từ chối | Bài kiểm giao diện |
| P-2 | M5 | 11.1 | "Được chia sẻ với tôi" | Mục riêng trong thanh bên cho trang được chia sẻ mà không thấy trang cha | — | P1 | MVP | 1 | Vừa | Trang chia sẻ riêng luôn tìm thấy từ thanh bên | Bài kiểm PG thật + giao diện |
| A-1 | M7 | 17.1 | Gắn 7 bài kiểm hỏi đáp vào khóa tình huống | Đổi tên theo `ai_workspace_qa__…` (K9) | — | P2 | MVP | 0,5 | Thấp | Công cụ đếm phủ tăng thêm ~6 tình huống | `check.py` |
| **Q-1** | Ngang | — | Kiểm thử và sửa lỗi (mục 8.16) | Rà từng nút như ngày 12/12; sửa lỗi | toàn bộ | P0 | MVP | 3 | Vừa | `verify.py` 9/9; không còn nút chết | Toàn bộ |
| **R-1** | M9 | — | Đóng gói và phát hành nội bộ (mục 8.17) | Dockerfile, compose đủ máy chủ + PG, ghi chú phát hành | Q-1 | P0 | MVP | 2 | Vừa | Chạy được trên máy sạch bằng một lệnh | Kiểm trên máy sạch |

**Tổng MVP còn lại (cộng từ bảng trên):** đủ mọi việc **32,5 công**; dời S-2, S-3, S-4, O-2 sang Beta còn **23,5 công**; trong đó riêng việc P0 là **17 công**. Quỹ thời gian từ 14/12 tới 31/12: 14 ngày làm việc, hoặc 18 ngày nếu làm cả cuối tuần như bảng tiến độ đang xếp.

### 5.2 Beta và GA — mức epic

| Mã | Module | FR | Epic | Đợt | Công | Phụ thuộc |
|---|---|---|---|---|---|---|
| E-B1 | M4 | 11.1, 15.1 | Cùng sửa + con trỏ + offline ghi được (S-2 → S-4, O-2), nếu không làm trong MVP | Beta | 7–9 | S-1 |
| E-B2 | M3 | 07.1 | View lịch, thư viện, dòng thời gian (5 tình huống đang thiếu bài kiểm) | Beta | 4 | D-1 |
| E-B3 | M3 | 07.2 | Quan hệ, cột tổng hợp, công thức | Beta | 6 | D-1 |
| E-B4 | M3 | 07.3 | Tự động hoá: đổi trạng thái thì giao việc, gửi thông báo | Beta | 4 | E-B3, C-4 |
| E-B5 | M3 | 19.1 | Giao việc trên bảng: kiểu cột Người, hạn chót, việc con, phụ thuộc | MVP/Beta | 3 + 3 | D-1, C-4 |
| E-B6 | M2 | 10.1 | Chế độ đọc | Beta | 1,5 | — |
| E-B7 | M5 | 11.3 | Xuất bản trang ra web, kiểm PII trước khi xuất bản | Beta | 4 | M7 (pii-shield), AUTH |
| E-B8 | M6 | 13.1 | Tìm theo vector và đồ thị liên kết (Qdrant, bge-reranker, PageRank cá nhân hoá) | Beta | 6 | — |
| E-B9 | M7 | 17.1 | Trích dẫn theo khối (K5), cắm mô hình thật (K4), tự điền cột | Beta | 1 + 2 + 4 | D-1 |
| E-B10 | M8 | 18.1 | API công khai, webhook, cổng MCP | Beta | 6 | M5 (token) |
| E-B11 | M5 | 20.1 | Nhật ký kiểm toán đầy đủ (mở rộng `permission_audit_logs`) | Beta | 2 | — |
| E-B12 | M3 | 21.1 | Phê duyệt tài liệu gắn với phiên bản trang | Beta | 4 | M4 (phiên bản) |
| E-G1 | M2 | 05.4 | Ghi âm và gỡ băng | GA | 5 | M7 |
| E-G2 | M8 | 16.1 | Web clipper từ VietBrowser | GA | 3 | E-B10 |
| E-G3 | M8 | 04.1, 08.1 | Thông tin cuộc họp từ VietCalendar; nhúng khối vào VietMail | Beta / GA | 3 + 3 | E-B10 |
| E-G4 | M5 | 20.2 | Đăng nhập một lần OIDC + SCIM (K3) | GA — nhưng xem mục 7 | 5 | — |
| E-G5 | M9 | 20.3 | Sao lưu, phục hồi theo thời điểm, có diễn tập | GA | 3 | R-1 |
| E-G6 | M9 | 20.4 | Triển khai trên máy chủ của khách, mô hình ngôn ngữ chạy nội bộ | GA | 4 | R-1, E-G4 |
| E-G7 | M6 | 13.1 | Tìm chữ trong ảnh | GA | 4 | — |

**[Đề xuất]** E-G4 đang ở GA theo bảng, nhưng **không có nó thì không triển khai ra ngoài máy phát
triển được** (K3). Tách phần tối thiểu — đăng nhập bằng mật khẩu hoặc qua mạng nội bộ, ~1,5 công — đưa
lên trước mọi buổi demo trên máy khác hoặc bản phát hành R-1; phần OIDC/SCIM giữ ở GA.

---

## 6. Tổ chức đội và chia việc

### 6.1 So sánh cách chia

| Cách chia | Ưu | Nhược | Hợp với VietNotion? |
|---|---|---|---|
| Theo tầng (frontend / backend / AI / hạ tầng) | Mỗi người sâu một công nghệ | Mỗi tính năng cần 2–3 người phối hợp; ba đường ghi K1 chính là hậu quả kiểu chia này | Không |
| Theo tính năng | Một người làm trọn từ đầu đến cuối | Hai tính năng chạm cùng dữ liệu (bình luận và cùng sửa) dễ đè nhau | Một phần |
| Theo miền (module mục 3) | Ranh giới dữ liệu rõ, mỗi module một người sở hữu | Cần hợp đồng giữa module chốt sớm | **Có** |
| **Lai: sở hữu theo miền, làm theo tính năng** | Người sở hữu module duyệt mọi thay đổi chạm dữ liệu của module; tính năng vẫn giao trọn cho một người | Cần người giữ hợp đồng chung | **Đề xuất** |

### 6.2 Các kịch bản số người

| Số người | Phân công | Song song được | Nút thắt và cách giảm |
|---|---|---|---|
| **1 (hiện tại)** | AnhPT140 giữ cả 9 module | Không | Ưu tiên theo đường găng; làm các việc độc lập (D, I, X, P) xen giữa các phiên làm việc dài của M4; mỗi tối chạy `verify.py` |
| 2 | A: M4 + M2 (lõi soạn thảo và đồng bộ). B: M3 + M6 + M7 (dữ liệu, tìm kiếm, AI). M5, M9 chung | M4 và M3 song song hoàn toàn | Hợp đồng nội dung khối (A giữ); B duyệt mọi thay đổi chạm `retrieve()` |
| 3 | A: M4. B: M3 + giao việc. C: M2 + M6 + M7 | Ba luồng | A là đường găng: B và C không chạm `collab/` |
| 5 | Thêm D: M5 + M9 (xác thực, triển khai, kiểm toán). E: M8 (API, MCP, F-Eco) + kiểm thử | Năm luồng; F-Eco bắt đầu được | Một người giữ hợp đồng API công khai (E) |
| 8 | Tách M3 thành hai (bảng/view và công thức/tự động hoá), M7 thành hai (che PII và hỏi đáp), thêm một người QA | Đủ để chạy Beta song song với vá MVP | Họp đồng bộ hợp đồng mỗi tuần; một người làm trưởng kỹ thuật duyệt chéo module |

Cân tải theo công và độ khó, không theo số dòng FR: một dòng NOT-11.1 (cùng sửa) tốn hơn cả
NOT-01.1, 02.1, 03.1 cộng lại.

---

## 7. Hợp đồng dùng chung

Thứ tự chốt: **7.1 → 7.2 → 7.3** trước mọi việc song song; các mục sau chốt khi tới module liên quan.

1. **Hợp đồng nội dung khối — [Đã có, cần viết thành đặc tả].** Mỗi khối: `type` (16 loại, ràng
   buộc `page_blocks_type_known`), `content` là một dòng Markdown nhẹ, `props` là JSON, `position`
   số thực, `parent_block_id`. Nguồn sự thật hiện nằm rải ở `web/src/editor/serialize.ts` và
   `server/src/search_data/blocks.rs` — đưa vào `openspec/specs/pages/block-editor`.
2. **Hợp đồng quyền — [Đã có].** `effective_role(page, user)` là nguồn duy nhất; Rust gọi qua
   `authorize()`; mọi router mới phải được thêm vào bài kiểm canh router trong `data.rs`.
3. **Giao thức đồng bộ — [Chưa có, việc S-1].** Định dạng bản cập nhật CRDT theo khối; cách ghi
   ngược `page_blocks`; cách offline gửi thay đổi; neo nhận xét theo `block_id`.
4. **Hợp đồng truy xuất — [Đã có].** `retrieve(state, db, workspace, user, query, limit)`; mọi nguồn
   mới vào chỉ mục (hàng dữ liệu, chú thích viết tay) phải gắn `page_id` để đi qua bộ lọc quyền.
5. **Hợp đồng AI — [Đã có, trình biên dịch ép].** Chỉ `Gateway::send` gọi được mô hình; câu hỏi của
   người dùng phải nằm trong văn bản bị che, không trong tham số `Task`.
6. **Quy ước lỗi — [Đã có].** `ApiError`; lý do từ chối trả chữ thuần tiếng Việt; người ngoài nhận
   404 thay vì 403 để không lộ sự tồn tại.
7. **Sự kiện thông báo — [Có bảng, chưa có lược đồ chung].** `notification_outbox`: cần chốt các loại
   sự kiện (nhắc tên, giao việc, đổi trạng thái, xuất bản) trước C-4 và E-B4.
8. **Quy ước kiểm thử — [Đã có].** Tên bài kiểm bằng khóa tình huống đặc tả
   (`<nhóm>_<capability>__<tình_huống>`); `verify.py --ci` là cổng nghiệm thu.
9. **Thành phần giao diện — [Có từ 13/12].** Biến màu `--vn-*` theo bộ màu Orca; `Panel` cho hộp thoại;
   menu ⋯; mọi nút phải có trạng thái khoá khi không đủ quyền thay vì để máy chủ từ chối.

---

## 8. Lộ trình

Không đặt hạn mới; mốc lấy theo bảng tiến độ (MVP kết thúc 31/12/2026).

| Giai đoạn | Mục tiêu | Việc (theo thứ tự) | Làm song song | Mốc tích hợp | Bản demo được | Tiêu chí phát hành |
|---|---|---|---|---|---|---|
| **Nền** (14–16/12) | Chốt kiến trúc đồng bộ, dọn nợ nhỏ | S-1 (mentor duyệt), C-1, P-1, A-1, I-2 | — | ADR được duyệt | Không có gì mới bấm được — chủ yếu là quyết định | ADR qua `openspec validate` |
| **MVP** (16–31/12) | Đủ các dòng MVP bấm được | D-1 → D-2 → D-3 → D-4, C-2 → C-3 → C-4, I-1, X-1, O-1, P-2, D-5, **rồi S-2 → S-3 → S-4 nếu mentor giữ cùng sửa trong MVP**, Q-1, R-1 | Xen việc độc lập giữa các phiên làm việc dài | 23/12: bảng dữ liệu + bình luận; 28/12: đóng băng tính năng | Bảng dữ liệu và Kanban; bình luận có nhắc tên; nhúng; xuất toàn bộ; đọc offline | `verify.py` 9/9; rà từng nút; mọi dòng MVP bấm được |
| **Beta** | Cùng sửa đầy đủ (nếu dời), các dòng Beta | E-B1 → E-B9 (trích dẫn theo khối, mô hình thật) → E-B2 … E-B12 | M3 Beta song song với M4 | Mỗi epic một bản | Hỏi đáp có mô hình thật; xuất bản công khai | Đủ tình huống Beta có bài kiểm |
| **GA** | Doanh nghiệp dùng được | E-G4 (SSO) → E-G5, E-G6 → E-G1, E-G2, E-G3, E-G7 | F-Eco song song | — | Cài được trên máy chủ khách | Diễn tập sao lưu thành công; kiểm tra bảo mật |

**Phần nền phải kéo lên sớm dù thuộc đợt sau:**

- **S-1** (quyết định đồng bộ) tuy phục vụ cả Beta nhưng phải chốt ngay, vì nó quyết định cách neo
  nhận xét (MVP) và offline (MVP).
- **Phần tối thiểu của E-G4** (đăng nhập có mật khẩu) phải có trước khi chạy ở bất cứ đâu ngoài
  máy phát triển, dù SSO là GA.

---

## 9. Quy trình làm việc

- **Nhánh:** `main` luôn qua `verify.py`; mỗi việc một nhánh `area/<module>-<việc>` ngắn, gộp trong 1–3
  ngày. Với một người: vẫn tách nhánh để mỗi việc có một lần xem lại riêng.
- **Sở hữu mã:** theo module mục 3. Thay đổi chạm `permissions.rs`, hàm `effective_role`, `llm-gateway`
  hoặc hợp đồng nội dung khối cần ghi rõ trong mô tả thay đổi vì sao, kể cả khi chỉ có một người.
- **OpenSpec:** mỗi tính năng một `openspec/changes/<tên>`; tình huống viết trước, bài kiểm đặt đúng khóa
  tình huống; lưu trữ thay đổi khi xong.
- **Phạm vi một lần gộp:** một việc trong WBS; không gộp chung đổi giao diện với đổi lược đồ dữ liệu.
- **Migration:** số tăng dần, không bao giờ sửa migration đã chạy; mỗi lần gộp tối đa một migration;
  luôn có `down`.
- **Kiểm thử:** bài kiểm máy chủ chạy trên PostgreSQL thật (mỗi bài một schema riêng); giao diện bằng
  Vitest; mỗi lỗi sửa đi kèm bài kiểm tái hiện lỗi, và thử cài lại lỗi để chắc bài kiểm bắt được.
- **Kiểm thử tích hợp:** trước mỗi buổi demo, rà từng nút trên máy chủ và CSDL riêng (không dùng chung
  tab với người đang dùng), có một nút đối chứng để biết cách kiểm không chấm nhầm.
- **Xem xét bảo mật và quyền riêng tư:** mọi đường mới đọc nội dung trang phải có bài kiểm "trang ngoài
  quyền không lọt"; mọi đường mới gửi chữ ra ngoài phải đi qua `Gateway::send`.
- **Định nghĩa xong:** bấm được trong giao diện; có bài kiểm theo khóa tình huống; `verify.py` 9/9;
  không có nút bị máy chủ từ chối với người đang xem; ghi vào báo cáo ngày.

---

## 10. Rủi ro

| Rủi ro | Khả năng | Ảnh hưởng | Cách giảm |
|---|---|---|---|
| Không cắt phạm vi thì MVP không xong 31/12 (32,5 công / 14–18 ngày) | Chắc chắn | Trễ hạn | Mentor chọn cắt theo mục 1 |
| Thống nhất mô hình đồng bộ (K1) tốn hơn ước lượng | Cao | Trễ cùng sửa và offline | Quyết định S-1 sớm; phương án dời sang Beta có sẵn |
| Một người cho 9 module | Chắc chắn | Không làm song song được | Xen việc độc lập giữa các phiên làm việc dài; báo % theo giao diện bấm được |
| Neo nhận xét vỡ khi đổi CRDT (K2) | Cao nếu làm sai thứ tự | Nhận xét chỉ sai chỗ | C-1 neo theo `block_id` trước C-2 |
| Triển khai khi còn `DevAuthProvider` (K3) | Vừa | Ai cũng đóng giả được ai | Không triển khai trước phần tối thiểu của E-G4 |
| Demo AI bằng mô hình giả bị hiểu là chất lượng thật | Vừa | Mất tin cậy | Ghi rõ khi demo; trình diễn luồng quyền và che PII, không phải câu trả lời |
| Môi trường build lệch (K8), máy thiếu `node` | Đã xảy ra | Mất nửa ngày mỗi lần | Cài lại Command Line Tools, cài `node`; Dockerfile (R-1) |
| Bảng tiến độ báo cao hơn giao diện thật | Đã xảy ra 11/12 | Mất tin cậy với mentor | Cập nhật % theo mục 2.3 |

---

## 11. Ma trận truy vết FR

| FR | Nội dung | Module | Việc | Đợt | Trạng thái giao diện [Đã kiểm] | Nghiệm thu (đặc tả / bài kiểm) |
|---|---|---|---|---|---|---|
| NOT-01.1 | Trang lồng nhau, không gian nhóm | M1 | — | MVP | Xong | `pages/page-tree` (8) |
| NOT-02.1 | Soạn theo khối, `/`, kéo thả, phím tắt | M2 | — | MVP | Xong | `pages/block-editor`, `block-input` |
| NOT-03.1 | Định dạng, việc cần làm, callout, toggle | M2 | — | MVP | Xong | `pages/block-input` |
| NOT-04.1 | Bảng, tệp, ảnh, link, nhúng; họp từ VietCalendar | M2, M8 | I-1, E-G3 | MVP; Beta | Thiếu nhúng | `pages/embeds` (7) |
| NOT-05.1 | Công thức toán | M2 | — | MVP | Xong | `pages/math-blocks` (4) |
| NOT-05.2 | Khối mã tô màu | M2 | — | MVP | Xong | `pages/code-blocks` (4) |
| NOT-05.3 | Mermaid, PlantUML | M2 | — | Beta | Xong | `pages/diagram-blocks` (5) |
| NOT-05.4 | Ghi âm, gỡ băng | M2, M7 | E-G1 | GA | Chưa | `pages/audio-notes` (5, chưa có bài kiểm) |
| NOT-06.1 | Khung viết tay | M2 | I-2 | GA | Xong khung; thiếu chú thích | `pages/handwriting` (4) |
| NOT-07.1 | Bảng có kiểu cột, view, lọc/sắp/nhóm | M3, M6 | D-1…D-5, E-B2 | MVP / Beta | Chỉ máy chủ | `databases/tables`, `filter-sort-group`, `views` |
| NOT-07.2 | Quan hệ, tổng hợp, công thức | M3 | E-B3 | Beta | Chưa | `relations-rollups-formulas` (8, chưa có bài kiểm) |
| NOT-07.3 | Tự động hoá | M3 | E-B4 | Beta | Chưa | `automations` (9, chưa có bài kiểm) |
| NOT-08.1 | Liên kết, liên kết ngược; nhúng vào VietMail | M6, M8 | E-G3 | MVP; GA | Xong phần MVP | `pages/page-links` (6) |
| NOT-09.1 | Mẫu trang | M1 | — | MVP | Xong | `pages/templates` (7) |
| NOT-10.1 | Chế độ đọc | M2 | E-B6 | Beta | Chưa | `pages/reading-mode` (4, chưa có bài kiểm) |
| NOT-11.1 | Cùng sửa, con trỏ; quyền theo trang | M4, M5 | S-1…S-5, P-1, P-2 | MVP | Quyền xong; cùng sửa chưa | `realtime-editing` (8), `workspaces-permissions` (9), `tests/sharing_api.rs` |
| NOT-11.2 | Bình luận, nhắc tên, thông báo | M4 | C-1…C-4 | MVP | Chỉ máy chủ | `comments-mentions` (8) |
| NOT-11.3 | Xuất bản công khai, kiểm PII | M5, M7 | E-B7 | Beta | Chưa | `public-sharing` (8, chưa có bài kiểm) |
| NOT-12.1 | Lịch sử phiên bản | M4 | — | MVP | Xong | `version-history` (6) |
| NOT-13.1 | Tìm không dấu; vector, đồ thị; chữ trong ảnh | M6 | D-5, E-B8, E-G7 | MVP / Beta / GA | Xong phần MVP | `vietnamese-search` (14) |
| NOT-14.1 | Nhập, xuất, xuất toàn bộ | M6 | X-1 | MVP | Thiếu xuất toàn bộ | `search-data/import` (9), `export` (5) |
| NOT-15.1 | Offline | M4 | O-1, O-2 | MVP | Chỉ máy chủ | `offline-sync` (7) |
| NOT-16.1 | Web clipper | M8 | E-G2 | GA | Chưa | `f-eco/web-clipper` (4, chưa có bài kiểm) |
| NOT-17.1 | Viết, tóm tắt, dịch; hỏi đáp có dẫn nguồn; tự điền cột | M7 | A-1, E-B9 | MVP / Beta | MVP xong; hỏi đáp có (mô hình giả, trích theo trang) | `in-page-writing` (7), `workspace-qa` (8), `tests/assistant_chat.rs` |
| NOT-18.1 | API, webhook, MCP | M8 | E-B10 | Beta | Chưa | `public-api` (9), `mcp-gateway` (5), chưa có bài kiểm |
| NOT-19.1 | Giao việc trên bảng | M3 | E-B5 | MVP / Beta | Chưa | Chưa có đặc tả — cần viết |
| NOT-20.1 | Nhật ký kiểm toán | M5 | E-B11 | Beta | Chưa | Chưa có đặc tả |
| NOT-20.2 | SSO | M5 | E-G4 | GA | Chưa | `f-eco/sso` (8, chưa có bài kiểm) |
| NOT-20.3 | Sao lưu, phục hồi | M9 | E-G5 | GA | Chưa | Chưa có đặc tả |
| NOT-20.4 | Triển khai trên máy chủ khách | M9 | R-1, E-G6 | GA | Chưa | Chưa có đặc tả |
| NOT-21.1 | Phê duyệt tài liệu | M3 | E-B12 | Beta | Chưa | Chưa có đặc tả |

Kiểm tra đủ: 31/31 dòng FR có ít nhất một việc hoặc đã xong; mọi việc trong mục 5 có sản phẩm bàn
giao và người làm. Năm dòng thêm ngày 12/12 (19.1, 20.1, 20.3, 20.4, 21.1) **chưa có đặc tả** — viết
đặc tả là việc đầu tiên của mỗi epic tương ứng.

---

## 12. Việc làm ngay

1. **Mentor quyết** (trước 16/12): giữ cùng sửa có con trỏ và offline ghi được trong MVP 31/12, hay
   dời sang Beta và làm phần tối thiểu (S-5 ai đang xem, O-1 đọc offline).
2. **Cập nhật bảng tiến độ** theo mục 2.3: nâng 8.9 Mẫu và 8.11 History lên 100%; hạ 8.13
   Import/Export về ~85% (thiếu xuất toàn bộ); ghi rõ 8.7 và 8.14 mới có máy chủ.
3. **Viết ADR đồng bộ (S-1)** — nửa công, mở khoá mọi việc của M4.
4. **Bắt đầu D-1 (bảng có kiểu cột)** ngay — việc lớn nhất, không phụ thuộc quyết định đồng bộ.
5. **Neo nhận xét theo khối (C-1)** trước khi làm giao diện nhận xét.
6. Sửa môi trường: cài lại Command Line Tools, cài `node` — hiện đang dùng bản tạm sẽ mất.
