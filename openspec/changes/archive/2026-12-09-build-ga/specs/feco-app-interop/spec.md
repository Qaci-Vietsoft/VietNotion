# Spec Delta

## Purpose

**Đợt:** GA

Nhúng khối VietNotion vào thư VietMail, khối hiện nội dung mới nhất cho người nhận có quyền
xem. Tương ứng phần "nhúng khối VietNotion vào VietMail: GA" của dòng Liên kết.

## ADDED Requirements

### Requirement: Nhúng khối VietNotion vào VietMail

Hệ thống SHALL cấp cho VietMail một cách nhúng khối VietNotion vào thư, trong đó khối hiện nội
dung mới nhất cho người nhận có quyền xem.

#### Scenario: Người nhận có quyền xem
- **WHEN** người nhận thư có quyền xem trang gốc mở thư chứa khối nhúng
- **THEN** khối hiện nội dung mới nhất của trang gốc

#### Scenario: Người nhận không có quyền xem
- **WHEN** người nhận thư không có quyền xem trang gốc
- **THEN** khối hiện lời nhắn xin quyền và không lộ nội dung trang
