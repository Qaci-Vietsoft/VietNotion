# Bộ xác minh VietNotion (`tools/verify`)

Chạy đủ bốn tầng kiểm chứng (Functional, UI/UX, System, Red-Team) trong một lệnh:

```sh
uv run --quiet tools/verify/verify.py
```

Kiểm thử thêm bằng trình duyệt thật của Orca (desktop `1280x800` và di động `390x844`):

```sh
uv run --quiet tools/verify/verify.py --with-orca-browser
```

Chạy ở chế độ CI (không đòi hỏi CLI cục bộ như `openspec` hay Orca desktop):

```sh
uv run --quiet tools/verify/verify.py --ci
```
