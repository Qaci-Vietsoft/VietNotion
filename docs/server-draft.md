> **Bản nháp, không phải tài liệu có thẩm quyền.** Viết ngày 07/12/2026, trước khi có đặc tả
> OpenSpec, nên nhiều chỗ còn bàn về một bản thử trong trình duyệt nay đã bị xóa khỏi repo.
> Tài liệu có thẩm quyền là `openspec/specs/`. Giữ lại file này vì phần
> lược đồ cơ sở dữ liệu, danh sách API và giao thức đồng bộ vẫn dùng được khi bắt tay làm.

# VietNotion: thiết kế server và đăng nhập

Bản đề xuất ngày 07/12/2026, chưa có mã. Các mục ghi (QĐ n) phụ thuộc vào quyết định ở [mục 10](#10-quyết-định-cần-chọn); phần còn lại viết theo phương án khuyến nghị.

## Làm tiếp từ đây (ghi ngày 07/12/2026)

Tạm dừng trước khi viết mã đợt 1.

**Đã xong**

- Chọn Rust (QĐ 1) và PostgreSQL (QĐ 2). QĐ 3–7 và số người dùng dự kiến chưa trả lời; đợt 1 không cần.
- Cài Rust 1.100.1 bằng `rustup` (kèm clippy, rustfmt). Terminal mở từ trước cần chạy `. "$HOME/.cargo/env"`.
- Tải image `postgres:17`. Chưa tạo container nào.
- Gộp `main` vào `server` (e8cb83d), gồm phần soạn thảo và tiến độ. Chưa push.

**Đợt 1, chưa viết dòng nào**

1. `vietnotion-app/server/`: axum phục vụ đúng `index.html`, `css/`, `js/`; có `README.md` ghi cách chạy và `.gitignore` cho `target/`.
2. `docker-compose.yml` cho Postgres.
3. Migration bằng `sqlx`, `/api/health`, test rằng thư mục `server/` và `docs/` không bị phục vụ ra ngoài.

Cả server lẫn Postgres chỉ nghe `127.0.0.1` (trong compose phải ghi `127.0.0.1:cổng:5432`, nếu không máy khác cùng mạng vào được). Chạy Docker không đưa gì lên internet; công khai là đợt 6 và phải được đồng ý trước.

**Cần xem lại trước đợt 3:** mục 1 đọc mã trước khi gộp. Bảng vẽ nay có thêm hình, chữ rời và mũi tên (nằm trong `page.notes`, phân biệt bằng trường `kind`), nên server phải kiểm cả các trường mới. Lỗi mất ảnh ở `docLoadImage` vẫn còn trong `editor.js`.

## 1. Hiện trạng ảnh hưởng đến thiết kế

Đã đọc `main` (f1e23eb), phần `editor.js` đang sửa chưa commit ở worktree `editor`, và `vietnotion_technical.md`. Nhánh `server` đang sau `main` 4 commit.

| Hiện trạng | Hệ quả cho server |
|---|---|
| Cả ứng dụng là một object `state` trong `localStorage['vietnotion.v1']`; sửa trực tiếp rồi gọi `save()` | Chèn đồng bộ tại `save()`: so `state` với bản đã đồng bộ để sinh thao tác. Các mảng (soạn thảo, bảng việc, bảng vẽ) gần như không phải sửa |
| `uid()` là 8 ký tự `Math.random` | Dễ đoán, có thể trùng giữa nhiều người. Đổi sang 16 byte từ `crypto.getRandomValues` (`randomUUID` không có trên http ngoài localhost) |
| `duplicatePage` chỉ đổi id trang; id khối, cột, thẻ bị lặp giữa các trang | Khóa chính của nội dung trang phải là `(page_id, id)` |
| Thứ tự trang, khối, thẻ là vị trí trong mảng | Server cần khóa thứ tự `pos` (fractional index) |
| Việc nhỏ `card.checks[]` không có id | Thêm `id` |
| `page.boardView`, `page.canvasView` (lọc, thu phóng) nằm trong trang, và được tạo ngay khi vẽ màn hình | Là tùy chọn riêng của người xem, lưu theo người dùng; nếu không, người chỉ xem cũng phát sinh ghi |
| `render()` vẽ lại cả khung; các hàm xử lý sự kiện giữ tham chiếu đến object | Thay đổi từ người khác phải sửa object tại chỗ, và hoãn vẽ lại khi đang gõ (Telex, VNI) |
| Ảnh lưu `data:` trong `block.src`; mã chỉ hiện `src` bắt đầu bằng `data:image/` | Chuyển sang file thì `editor.js` phải chấp nhận thêm `/api/files/…` |
| `docLoadImage` (đang sửa ở `editor`) so `localStorage[KEY]` với `state` để biết bộ nhớ đầy, nếu khác thì bỏ ảnh | Chế độ server ghi cache ở khóa khác sẽ làm **mọi ảnh bị bỏ**. Cần cho `save()` trả về đúng/sai và `editor.js` dùng giá trị đó |
| Ứng dụng luôn giả định có ít nhất một trang, và mọi thứ đều sửa được | Người mới được tạo sẵn một trang; cần chế độ chỉ đọc cho quyền xem |

Bảng mô tả kỹ thuật là đích của sản phẩm (React, TipTap, Yjs, Rust). Bản thử hiện là JS thuần, không build. Thiết kế này dựng server theo bảng đó và **không** viết lại giao diện.

## 2. Kiến trúc

```
Trình duyệt (vietnotion-app, thêm js/sync.js)
   │  HTTP JSON + cookie phiên; WebSocket nhận thay đổi
Server Rust: axum + sqlx   (phục vụ luôn index.html, css/, js/ nên cùng origin, không cần CORS)
   │
PostgreSQL            thư mục file ảnh (sau đổi sang S3)
```

- Mở `index.html` bằng `file://` vẫn chạy như cũ, chỉ dùng `localStorage`. `sync.js` chỉ hoạt động khi trang được tải qua http(s) (QĐ 6).
- Một tiến trình server, chưa cần Redis.
- Mã server đặt ở `vietnotion-app/server/`. Chỉ phục vụ đúng `index.html`, `css/`, `js/`.

## 3. Bảng dữ liệu

Khối, cột, thẻ, việc nhỏ, ghi chú, đường nối, nét vẽ, cột dữ liệu dùng chung một bảng `items`. Một giao thức đồng bộ cho tất cả, và trường mới do agent khác thêm được lưu nguyên, không cần đổi bảng.

```sql
users(id uuid pk, email text unique, name text, password_hash text,
      created_at timestamptz, disabled_at timestamptz)
identities(user_id, issuer text, subject text, pk(issuer, subject))   -- để sau, cho OIDC
sessions(token_hash bytea pk, user_id, created_at, expires_at, last_seen_at)
invites(token_hash bytea pk, workspace_id, email text, role text, created_by,
        expires_at, used_at)

workspaces(id uuid pk, name text, seq bigint default 0)
members(workspace_id, user_id, role text check (role in ('admin','member')),
        pk(workspace_id, user_id))

pages(id text pk, workspace_id, parent_id text references pages,
      pos text collate "C", title text, inherit boolean default true,
      field_seq jsonb,                  -- {trường: seq lần đổi cuối}
      created_by, created_at, updated_at,
      deleted_at timestamptz, trash_root text)       -- thùng rác
page_grants(page_id, user_id,
      role text check (role in ('owner','edit','comment','view','none')),
      pk(page_id, user_id))

items(page_id text, id text, kind text,   -- block|column|card|check|note|link|stroke|prop
      parent_id text,                     -- card → column, check → card
      pos text collate "C", data jsonb, field_seq jsonb,
      deleted_at timestamptz, updated_by, pk(page_id, id))

ops(workspace_id, seq bigint, page_id, user_id, op_id text, body jsonb, at timestamptz,
    pk(workspace_id, seq), unique(user_id, op_id))

user_prefs(user_id pk, accent text, current_page text, tab text)
user_page_prefs(user_id, page_id, board_view jsonb, canvas_view jsonb, pk(user_id, page_id))
files(id uuid pk, page_id, mime text, size int, sha256 bytea, created_by, created_at)
```

- `seq` lấy bằng `update workspaces set seq = seq + 1 … returning` trong cùng giao dịch. Cách này xếp hàng các lần ghi trong một không gian, nên `seq` đúng thứ tự commit (sequence thường không bảo đảm).
- Chuyển thẻ sang cột khác chỉ đổi `parent_id` và `pos`, nên không bị nhân đôi khi hai người cùng kéo.
- Chuyển trang: server kiểm bằng recursive CTE, không cho vào trang con của chính nó.
- `page_links`, chỉ mục tìm kiếm, lịch sử phiên bản chưa làm. Liên kết ngược và tìm không dấu vẫn chạy ở client trên các trang người đó được xem.

## 4. API

Tất cả dưới `/api`, JSON, cần phiên trừ `register`, `login`, `health`.

| Phương thức, đường dẫn | Việc |
|---|---|
| `POST /auth/register` `{invite, email, name, password}` | Tạo tài khoản từ lời mời |
| `POST /auth/login`, `POST /auth/logout`, `POST /auth/password` | Phiên, đổi mật khẩu |
| `GET /me`, `PUT /me/prefs` | Người dùng, không gian, tùy chọn riêng |
| `GET/POST /workspaces/{ws}/members`, `PATCH/DELETE …/{user}`, `POST …/invites` | Thành viên (admin) |
| `GET /workspaces/{ws}/snapshot` | `{seq, pages, trash, roles}`, cùng hình dạng `state` hiện tại, chỉ trang được xem |
| `POST /workspaces/{ws}/ops` | Gửi một loạt thao tác |
| `GET /workspaces/{ws}/changes?since=seq` | Lấy phần thiếu sau khi mất mạng |
| `GET /workspaces/{ws}/live` (WebSocket) | Đẩy thay đổi, ai đang mở trang nào |
| `GET/PUT /pages/{id}/access` | Xem và đặt quyền (owner của trang) |
| `DELETE /pages/{id}` | Xóa vĩnh viễn từ thùng rác (owner) |
| `POST /workspaces/{ws}/import` | Nhập file JSON đã xuất |
| `POST /files`, `GET /files/{id}` | Ảnh, kiểm quyền theo trang |
| `GET /health` | Kiểm server và DB |

Thao tác: `page.create | page.patch | page.move | page.trash | page.restore | item.put | item.patch | item.delete`.

```json
{ "opId": "c1-000123", "type": "item.patch", "page": "…", "id": "…",
  "base": 481, "set": { "text": "Mục tiêu quý 1" } }
```

Trả về cho từng thao tác: `ok` (kèm `seq`), `conflict` (kèm giá trị hiện tại), `denied` hoặc `invalid`. Gửi lại cùng `opId` không áp dụng hai lần.

## 5. Đăng nhập (QĐ 4)

- Email và mật khẩu, băm argon2id, tối thiểu 10 ký tự. Chỉ đăng ký được bằng link mời; không cần máy chủ gửi mail. Quên mật khẩu: admin tạo link đặt lại.
- Admin đầu tiên tạo bằng lệnh trên máy chủ (`vietnotion-server create-admin`).
- Phiên lưu ở server, không dùng JWT: token ngẫu nhiên 32 byte trong cookie `HttpOnly; SameSite=Lax; Secure`, DB chỉ giữ SHA-256. Hết hạn sau 30 ngày không dùng. Đăng xuất hoặc khóa tài khoản thì phiên và WebSocket bị cắt ngay.
- Chống CSRF: yêu cầu ghi phải đúng `Origin` và `Content-Type`; WebSocket cũng kiểm `Origin`. Giới hạn số lần đăng nhập sai theo email và IP.
- OIDC với PKCE cho F-Eco làm sau, qua bảng `identities`. Chưa biết F-Eco có hỗ trợ OIDC không.

## 6. Phân quyền theo trang

Vai trò: `owner` > `edit` > `comment` > `view`. Chưa có nhận xét nên `comment` tạm như `view`.

Quyền của người U trên trang P, tính trong **một** hàm dùng chung cho API, WebSocket, file, nhập và xuất:

1. Không phải thành viên không gian: không có quyền.
2. Đi từ P lên gốc, gặp `page_grants` đầu tiên của U thì lấy vai trò đó (`none` là chặn).
3. Gặp trang có `inherit = false` mà chưa thấy gì thì dừng: không có quyền.
4. Lên tới gốc mà không thấy gì: `edit` (cả không gian cùng sửa).

- Trang gốc mới mặc định riêng tư: `inherit = false`, người tạo là `owner` (QĐ 5). Trang con thừa hưởng trang cha.
- Chỉ trang gốc ghi `owner` cho người tạo. Trang con không ghi riêng, nên mất quyền ở trang cha là mất luôn quyền ở các trang con thừa hưởng. Ai đặt `inherit = false` cho một trang con thì được ghi `owner` ở đó.
- Chuyển trang cần quyền `edit` ở cả trang và nơi đến; nếu làm thêm người xem được thì client hỏi lại. Đưa trang con ra gốc thì server chép quyền đang có vào trang đó, để việc kéo thả không tự công khai trang riêng tư.
- Cho vào thùng rác cần quyền `edit` trên **cả cây**, kể cả trang con người đó không thấy; thiếu thì từ chối. Nhân bản chỉ chép trang người đó xem được.
- `view` không được gửi thao tác. Client khóa ô nhập, nhưng chỗ chặn thật là server.
- Được xem trang con nhưng không được xem trang cha: snapshot trả `parent: null` để trang hiện ở ngoài cùng.
- Đổi quyền: server báo client tải lại snapshot; trang mất quyền bị xóa khỏi cache máy.
- Admin không tự đọc được trang riêng tư (QĐ 5). Khi gỡ một thành viên, admin được nhận lại quyền `owner` trang của người đó, có ghi nhật ký.

Dữ liệu của người khác là dữ liệu không tin cậy. `canvas.js` ghép `note.color` vào chuỗi `style`, nên server phải kiểm: màu đúng `#rrggbb`, tọa độ là số, `src` ảnh chỉ là `/api/files/…` hoặc `data:image/`. Thêm header CSP `default-src 'self'` (cho phép inline style, ảnh `data:` và `blob:`).

## 7. Chuyển dữ liệu từ localStorage

`file://` và `http://server` là hai origin khác nhau, nên **trang trên server không đọc được dữ liệu đang nằm trong bản mở từ file**. Đường chuyển là file JSON:

1. Ở bản `file://`: bấm "Xuất dữ liệu".
2. Ở bản server, sau khi đăng nhập: bấm "Nhập dữ liệu". Server đọc trước và báo số trang, thẻ, ảnh, phần bị bỏ; người dùng xác nhận.
3. Server nhập trong một giao dịch: cấp id trang mới và sửa liên kết `[[id]]`; thêm id cho việc nhỏ; gán `pos` theo thứ tự mảng; tách ảnh `data:` ra file; trang trong thùng rác giữ ở thùng rác; `boardView`, `canvasView`, màu nhấn thành tùy chọn riêng.
4. Nhập **thêm**, không ghi đè: nằm dưới một trang riêng tư "Nhập từ máy (ngày)". Nhập lại cùng một file thì cảnh báo.
5. File và `localStorage` cũ giữ nguyên.

Hai chỗ phải chặn trong chế độ server:

- Nút nhập hiện tại thay cả `state`. Nếu để nguyên, đồng bộ sẽ hiểu là xóa mọi trang. `sync.js` thay hàm này bằng luồng ở trên.
- Khi cache trống, `core.js` tạo trang mẫu `seed()`. Không được đẩy trang mẫu lên server.

## 8. Đồng bộ khi nhiều người sửa (QĐ 3)

**Gửi.** `sync.js` bọc `save()`: chờ khoảng 500 ms, so `state` với bản `shadow` (bản server đã xác nhận), sinh thao tác, xếp vào hàng đợi lưu trên máy, gửi lần lượt. Mất mạng thì hàng đợi giữ lại. Cache theo từng người dùng (`vietnotion.server.<userId>`), đăng xuất thì xóa; còn thao tác chưa gửi thì hỏi trước.

**Nhận.** Qua WebSocket (trước đợt 5: hỏi `changes` định kỳ). Áp vào cả `shadow` và `state`, sửa object tại chỗ. Đang gõ hoặc đang `isComposing` trong vùng bị đổi thì đợi rời ô mới vẽ lại.

**Xung đột** xét theo từng trường, nhờ `base` và `field_seq`:

| Tình huống | Xử lý |
|---|---|
| Hai người sửa hai khối, hai thẻ, hoặc hai trường khác nhau | Giữ cả hai |
| Cùng một trường không phải chữ (tick, màu, hạn, vị trí) | Ai đến sau thắng |
| Cùng một trường chữ (`text`, `title`, `desc`) | Không đè. Người đến sau thấy cả hai bản và chọn |
| Một người xóa, một người sửa | Xóa thắng; bản xóa mềm, người sửa được báo và khôi phục được |
| Hai chuyển trang tạo vòng | Server từ chối thao tác đến sau |

Hiện tên người đang đứng ở khối nào để ít đụng nhau.

**Giới hạn:** hai người gõ cùng một đoạn cùng lúc sẽ gặp hộp chọn, không tự trộn như Notion. Bảng trong tài liệu là một khối, nên sửa hai ô cùng lúc cũng tính là xung đột. Muốn trộn từng ký tự phải dùng Yjs/yrs như bảng mô tả: cần thư viện ngoài và nối lại ô soạn thảo, hợp lý nhất khi chuyển sang TipTap. Lúc đó đổi riêng phần chữ của `block` sang Y.Doc, phần còn lại giữ nguyên.

## 9. Các đợt

Mỗi đợt xong là chạy và kiểm được.

| Đợt | Làm gì | Kiểm xong khi |
|---|---|---|
| 0. Chuẩn bị | Chốt mục 10, cài công cụ, đợi `editor` và `progress` commit, đưa `main` vào `server` | Nhánh `server` có mã mới nhất |
| 1. Khung server | axum phục vụ ứng dụng, Postgres bằng `docker compose`, migration, `/health` | Mở `localhost` dùng như bản cũ; `file://` vẫn chạy |
| 2. Đăng nhập | Lời mời, đăng ký, đăng nhập, đăng xuất, tạo admin | Chưa đăng nhập thì mọi API dữ liệu trả 401 |
| 3. Lưu trên server, một người | `items`, snapshot, ops, `sync.js`, nhập JSON, kiểm dữ liệu | Sửa ở Chrome, tải lại Safari thấy; nhập file cũ đủ trang, thẻ, ghi chú; hai tab không đè mất chữ |
| 4. Nhiều người, phân quyền | Thành viên, `page_grants`, màn hình chia sẻ, chế độ chỉ đọc, thùng rác theo quyền | Test tự động: mỗi vai trò gọi từng API; người ngoài không thấy trang qua bất kỳ đường nào |
| 5. Cùng sửa | WebSocket, áp thay đổi tại chỗ, hộp xung đột, ai đang xem, ngắt khi mất quyền | Hai người sửa cùng trang thấy nhau trong 1 giây; gõ Telex không bị ngắt |
| 6. Đưa lên mạng | Ảnh thành file, HTTPS, sao lưu và thử khôi phục DB | Người ngoài mạng đăng nhập được; khôi phục từ bản sao lưu thành công |
| Sau đó | Yjs, OIDC F-Eco, link công khai, lịch sử phiên bản, tìm kiếm ở server, API token | |

**Phải đổi file chung** (theo `AGENTS.md`, cần điều phối đồng ý): `index.html` (nạp `sync.js`), `core.js` (`uid`, `save` trả kết quả, khởi động chế độ server, chỉ đọc), `editor.js` (ảnh), `AGENTS.md` (thêm mảng server; cho phép `sync.js` gọi mạng khi chạy qua http), `README.md`.

## 10. Quyết định cần chọn

| QĐ | Câu hỏi | Khuyến nghị | Phương án khác |
|---|---|---|---|
| 1 | Viết server bằng gì | **Rust (axum, sqlx)**, đúng bảng mô tả, sau này dùng được `yrs` | Python FastAPI: máy có sẵn công cụ, viết nhanh hơn, nhưng phải sửa bảng mô tả hoặc viết lại |
| 2 | Cơ sở dữ liệu | **PostgreSQL trong Docker** | SQLite: không cần Docker, đổi sang Postgres sau tốn công |
| 3 | Đồng bộ | **Theo từng khối/thẻ trước, Yjs sau** | Yjs ngay: trộn được từng ký tự, nhưng thêm thư viện, có thể cần Node, sửa nhiều ở `editor.js`, chậm vài đợt |
| 4 | Đăng nhập | **Email, mật khẩu, link mời** | Google (cần tạo OAuth client); đợi OIDC F-Eco |
| 5 | Ai thấy trang | **Trang gốc mới là riêng tư; admin không đọc được** | Mặc định cả nhóm cùng sửa; admin thấy mọi trang |
| 6 | Giữ bản `file://` | **Giữ**, server là chế độ thêm | Bỏ, bắt buộc đăng nhập: mã đơn giản hơn |
| 7 | Chạy ở đâu | **Máy này đến hết đợt 5**, chọn VPS và tên miền ở đợt 6 | Thuê VPS ngay. Dùng trong LAN cũng cần HTTPS vì cookie `Secure` |

Cần hỏi thêm: dự kiến bao nhiêu người dùng? Thiết kế này (tải cả không gian một lần) hợp với một nhóm vài chục người, vài trăm trang; lớn hơn thì phải tải theo từng trang.

## 11. Công cụ trên máy

Kiểm ngày 07/12/2026: macOS 27.2.1, arm64, còn 329 GB.

| Công cụ | Tình trạng |
|---|---|
| Docker 29.8.2, Compose 5.6.0, Docker.app | Có, **daemon đang tắt** |
| Xcode Command Line Tools, git, gh | Có |
| uv 0.13.8, Python 3.12 | Có |
| sqlite3 3.54.0 | Có |
| Rust (rustup, cargo), Node, psql, Redis, Homebrew | Không có |

Cần cho phương án khuyến nghị (chưa cài gì, chờ đồng ý):

1. Rust qua `rustup`, cài vào thư mục người dùng, khoảng 1,5 GB.
2. Mở Docker Desktop và tải image `postgres:17`.
3. Các crate khai trong `Cargo.toml` tải khi build (axum, tokio, sqlx, argon2, serde, tower-http…). Migration nhúng trong server nên không cần `sqlx-cli`; `psql` dùng qua `docker compose exec`.

Chưa cần: Node (chỉ khi làm Yjs), Redis (chỉ khi nhiều máy chủ), Homebrew. Nếu chọn Python (QĐ 1) thì bỏ mục 1, dùng `uv`.
