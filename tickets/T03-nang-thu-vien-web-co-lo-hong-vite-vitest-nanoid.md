# T03: Nâng thư viện web có lỗ hổng (vite, vitest, nanoid, lodash-es)

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Chưa làm
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: (điền khi bắt đầu)

## Mục tiêu

Cùng lần quét: `vite` 6.0.11/5.4.21, `vitest` 2.1.8 + `tinypool`, `nanoid` 3.3.3/4.0.2, `lodash-es` 4.17.21, `@grpc/grpc-js` 1.9.16 ở `web/`.

## Xong khi

- [ ] `npm audit` không còn mức high trở lên, hoặc ghi rõ cái còn lại vì sao
- [ ] `tsc --noEmit`, `vitest run`, `npm run build` sạch
- [ ] Mở app thử: soạn thảo, bảng vẽ, sơ đồ Mermaid vẫn chạy

## Tệp liên quan

- `web/package.json`
- `web/package-lock.json`
