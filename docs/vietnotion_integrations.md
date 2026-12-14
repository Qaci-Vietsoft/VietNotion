# Tích hợp ngoài: token API, MCP, web clipper, webhook

Mọi tích hợp dùng **token API cá nhân** (`vnt_…`, tạo ở *🔌 Tích hợp → Token API*). Token hành động đúng bằng
quyền của chủ nó; quyền "đọc" thì không ghi được gì; token không quản lý được token. Chỉ mã băm được lưu.

```sh
curl -H "Authorization: Bearer vnt_…" https://<địa-chỉ>/api/workspaces
```

## Cổng MCP

`POST /api/mcp` (JSON-RPC 2.0, Streamable HTTP chế độ trả JSON, không SSE). Công cụ: `list_workspaces`,
`search_pages`, `read_page`; với token quyền ghi: `create_page`, `append_to_page`. Nội dung trả ra đã qua lớp che
PII của sản phẩm (căn cước, điện thoại, email, tên → chỗ giữ như `[SDT_1]`); chiều ghi không khôi phục chỗ giữ.

```sh
claude mcp add --transport http vietnotion https://<địa-chỉ>/api/mcp --header "Authorization: Bearer <TOKEN>"
```

## Web clipper

`POST /api/clip` `{workspace_id, parent_page_id?, title, url, markdown}` (token quyền ghi). Phía trình duyệt tự trích
nội dung (bookmarklet trong giao diện hoặc tiện ích `tools/clipper/`); máy chủ không tải trang web nào. Tuyến này mở
CORS vì xác thực bằng tiêu đề `Authorization`, không dùng cookie.

## Webhook

Quản trị viên đăng ký ở *🔌 Tích hợp → Webhook*: địa chỉ **https** (bị kiểm SSRF sau khi phân giải tên miền, không
theo chuyển hướng, hạn 5 giây) và danh sách sự kiện (cùng tên với nhật ký kiểm toán: `create`, `edit`, `share`,
`export`, `publish`…; để trống là mọi sự kiện). Gói tin chỉ có siêu dữ liệu, **không có nội dung trang**:

```json
{"event":"share","workspace_id":1,"page":{"id":7,"title":"Kế hoạch Q1"},
 "actor":{"id":2,"name":"Bình"},"detail":{"change":"grant","user":3},"at":1765700000}
```

Tiêu đề: `X-VietNotion-Event`, `X-VietNotion-Signature: t=<unix>,v1=<hex>`. Chữ ký là
`HMAC-SHA256(bí_mật, "<t>.<thân>")`. Bên nhận nên kiểm chữ ký bằng so sánh thời gian hằng và từ chối nếu `t` lệch quá vài phút:

```python
import hmac, hashlib, time
def valid(secret, header, body: bytes) -> bool:
    parts = dict(p.split("=", 1) for p in header.split(","))
    if abs(time.time() - int(parts["t"])) > 300:
        return False
    expected = hmac.new(secret.encode(), f'{parts["t"]}.'.encode() + body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(expected, parts["v1"])
```

Thử 3 lần (0 s, 2 s, 10 s); quá 10 lần thất bại liên tiếp thì webhook tự tắt. Bí mật chỉ hiện một lần lúc tạo.
Biến môi trường `VIETNOTION_WEBHOOK_ALLOW_PRIVATE=true` (chỉ để phát triển) cho phép đích là máy cục bộ; **không đặt trên bản triển khai**.
