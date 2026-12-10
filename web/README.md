# Giao diện web VietNotion

React + TipTap (ProseMirror). Bản dựng ra tệp tĩnh; `vietnotion-server` phục vụ chúng, không
có máy chủ Node nào trong sản phẩm đang chạy. Node chỉ là công cụ lúc dựng.

## Dựng và kiểm

```sh
cd web
npm ci
npm run build   # ghi vào ../vietnotion/crates/server/static/
npm test        # Vitest, gồm cả các cảnh bộ gõ tiếng Việt
npm run dev     # máy chủ dựng sẵn ở 5173, chuyển tiếp /api sang 127.0.0.1:3000
```

Thư mục `../vietnotion/crates/server/static/` **được commit**, nên `cargo run --bin server`
chạy được ngay mà không cần Node.

## Ràng buộc xuyên suốt: bộ gõ tiếng Việt

`src/editor/ime.ts` là **chỗ duy nhất** trả lời "có đang ghép chữ không". Trong lúc bộ gõ ghép
chữ, không bộ xử lý phím nào của ứng dụng — kể cả danh sách lệnh gạch chéo và gõ tắt Markdown
— được chạy.

`prosemirror-view` bản hiện tại **không** tự bỏ qua `keydown` khi đang ghép chữ, nên lá chắn
gắn một bộ bắt phím ở pha capture trên `document` và chỉ `stopImmediatePropagation`; cố ý
không gọi `preventDefault`, vì ngăn mặc định sẽ làm bộ gõ không chốt được chữ.

Hai bài kiểm giữ chỗ này:

- `src/editor/blockInput.test.ts` diễn lại một lượt ghép chữ Telex bằng **sự kiện thật**
  (`compositionstart` → `compositionupdate` → `compositionend`) kèm việc bộ gõ sửa thẳng DOM,
  rồi để ProseMirror đọc lại DOM. Bài kiểm chỉ bắn `keydown` sẽ xanh trong khi Telex thật vỡ.
- `src/editor/imeReact.test.tsx` dựng trình soạn thảo **qua React**, vì `EditorContent` dời
  `view.dom` sang nơi khác sau khi plugin đã dựng — một lỗi thật đã lọt qua bài kiểm dựng tay.

## Tên bài kiểm

Mỗi `#### Scenario:` của `openspec/specs/pages/block-input/` có một bài kiểm cùng tên khóa
(`pages_block_input__<tên tình huống bỏ dấu>`). `tools/scenario-coverage/check.py` quét cả
thư mục này nên những bài kiểm đó được tính vào độ phủ.

## Những gì chưa có

- Đổi tên trang: máy chủ chưa có đường sửa tiêu đề, nên tên đặt lúc tạo trang.
- Dấu nhấn mạnh trong dòng chỉ giữ `**đậm**`, `*nghiêng*`, `` `mã` ``; liên kết và gạch ngang
  chưa giữ khi lưu.
- Bảng cơ sở dữ liệu, con trỏ thời gian thực và bình luận thuộc đợt sau, không làm ở đây.
