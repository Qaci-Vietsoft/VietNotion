# T03: Nâng thư viện web có lỗ hổng (vite, vitest, nanoid, lodash-es)

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Xong (bản 1.4)
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: agent; sửa xung đột katex với T04 ở bản 1.4, PR #22 (đã merge)

## Mục tiêu

Cùng lần quét: `vite` 6.0.11/5.4.21, `vitest` 2.1.8 + `tinypool`, `nanoid` 3.3.3/4.0.2, `lodash-es` 4.17.21, `@grpc/grpc-js` 1.9.16 ở `web/`.

## Xong khi

- [x] `npm audit` không còn mức high trở lên, hoặc ghi rõ cái còn lại vì sao — `npm audit`: 0 lỗ hổng (từ 22)
- [x] `tsc --noEmit`, `vitest run`, `npm run build` sạch — tsc sạch, 246/246 test qua, build thành công
- [x] Mở app thử: soạn thảo, bảng vẽ, sơ đồ Mermaid vẫn chạy — soạn thảo gõ/lưu được, Mermaid dựng SVG khi gõ và sau khi tải lại, bảng vẽ nạp và công cụ phản hồi (chưa vẽ được hình bằng tay trên trình duyệt tự động)

## Tệp liên quan

- `web/package.json`
- `web/package-lock.json`
