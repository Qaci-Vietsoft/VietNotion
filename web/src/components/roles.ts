import type { PageRole } from "../api";

/** Bốn mức quyền trên một trang, tên gọi giống các ứng dụng ghi chú quen thuộc. */
export const PAGE_ROLES: { value: PageRole; label: string; hint: string }[] = [
  { value: "viewer", label: "Chỉ xem", hint: "Đọc nội dung, không sửa, không bình luận" },
  { value: "commenter", label: "Bình luận", hint: "Đọc và để lại bình luận" },
  { value: "editor", label: "Chỉnh sửa", hint: "Đọc, bình luận và sửa nội dung" },
  { value: "owner", label: "Toàn quyền", hint: "Mọi quyền, kể cả chia sẻ cho người khác" },
];

export function pageRoleLabel(role: string | null | undefined): string {
  return PAGE_ROLES.find((item) => item.value === role)?.label ?? role ?? "";
}

/** Bỏ tiền tố của tầng xác thực để người dùng đọc ra tên quen thuộc. */
export function displayName(subject: string): string {
  return subject.startsWith("dev:") ? subject.slice(4) : subject;
}
