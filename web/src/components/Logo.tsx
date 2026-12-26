/**
 * Logo VietNotion chính thức của bộ VietSoft (`VietSoft/assets/Apps/VietNotion.svg`, cũng ở
 * `public/icons/vietnotion.svg`): sổ tay trắng, dấu kẹp vàng trên nền xám than. Chép nguyên
 * hình, không vẽ lại; màu cố định, không đổi theo chế độ sáng/tối hay màu nhấn.
 */
export function Logo({ size = 28, className }: { size?: number; className?: string }) {
  return (
    <svg
      className={className ? `vn-brand-mark ${className}` : "vn-brand-mark"}
      width={size}
      height={size}
      viewBox="0 0 64 64"
      aria-hidden="true"
      focusable="false"
    >
      <rect width="64" height="64" rx="14" fill="#3F4655" />
      <path d="M17 10h29a4 4 0 0 1 4 4v36a4 4 0 0 1-4 4H17a5 5 0 0 1-5-5V15a5 5 0 0 1 5-5Z" fill="#FFF" />
      <path d="M20 10v44" fill="none" stroke="#3F4655" strokeWidth="3" />
      <path d="M36 9h9v18l-4.5-3.5L36 27Z" fill="#FFD184" stroke="#3F4655" strokeWidth="2.2" strokeLinejoin="round" />
      <path d="M27 34h14m-14 7h10" fill="none" stroke="#3F4655" strokeWidth="3.3" strokeLinecap="round" />
    </svg>
  );
}
