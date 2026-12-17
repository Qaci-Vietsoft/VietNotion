# T01: Sửa test sửa chung thời gian thực bị chập chờn

- **Phase**: 1
- **Ai làm**: Agent
- **Trạng thái**: Đang làm
- **Ước lượng**: 0,5 ngày
- **Phụ thuộc**: không
- **Người nhận / PR**: Agent (nhánh `ticket/t01-test-cho-su-kien`, PR ghi ở thân PR)

## Mục tiêu

Test `collaboration_realtime_editing` lúc đỏ lúc xanh trên CI (PR #15 đỏ, cùng mã trên main thì xanh). Test dựa vào `sleep`/`timeout` cố định nên phụ thuộc tốc độ máy CI.

## Xong khi

- [x] Chạy test 20 lần liên tiếp không lỗi (`cargo test -p vietnotion-server --test collaboration_realtime_editing` trong vòng lặp, có Postgres)
- [x] Không tăng thời gian chờ cho xong chuyện: chờ theo sự kiện (đợi tin nhắn cụ thể) thay vì ngủ cố định
- [ ] CI xanh trên PR

## Tệp liên quan

- `vietnotion/crates/server/tests/collaboration_realtime_editing.rs`
- `vietnotion/crates/server/src/collab/`
