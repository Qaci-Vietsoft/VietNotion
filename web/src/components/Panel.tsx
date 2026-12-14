import { useEffect, useRef, type ReactNode } from "react";
import { Icon, X } from "./icons";

/**
 * Hộp thoại dùng chung cho các màn hình phụ: mẫu trang, lịch sử, nhập tệp, trợ lý AI.
 *
 * Dựng trên `<dialog>` của trình duyệt chứ không tự làm lớp phủ, để được sẵn ba thứ mà bản tự
 * làm hay thiếu: bẫy tiêu điểm bên trong hộp, phím Esc đóng hộp, và phần còn lại của trang
 * được đánh dấu là không tương tác cho trình đọc màn hình.
 */
export function Panel({
  title,
  onClose,
  children,
  footer,
  wide,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const element = dialog.current;
    // jsdom chưa có `showModal`; thiếu nó thì hộp vẫn hiện, chỉ là không chặn nền.
    element?.showModal?.();
    return () => element?.close?.();
  }, []);

  return (
    <dialog
      ref={dialog}
      className={`vn-panel${wide ? " is-wide" : ""}`}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => {
        // Bấm ra ngoài hộp thì đóng; bấm bên trong thì không.
        if (event.target === dialog.current) onClose();
      }}
    >
      <header className="vn-panel-head">
        <h2>{title}</h2>
        <button type="button" className="vn-icon-button" onClick={onClose} aria-label="Đóng">
          <Icon as={X} />
        </button>
      </header>
      <div className="vn-panel-body">{children}</div>
      {footer ? <footer className="vn-panel-foot">{footer}</footer> : null}
    </dialog>
  );
}
