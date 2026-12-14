import { createRoot } from "react-dom/client";

import { App } from "./App";
// Dáng vẻ sẵn có của BlockNote phải vào trước `styles.css`, để phần tùy biến của VietNotion
// (bảng màu, hai kiểu khối riêng, danh sách lệnh) đè lên được.
import "@blocknote/mantine/style.css";
import "./styles.css";

const container = document.getElementById("root");
if (!container) throw new Error("Thiếu phần tử #root");
createRoot(container).render(<App />);

// Vỏ ứng dụng cho lúc mất mạng (`public/sw.js`). Chỉ ở bản dựng: lúc phát triển, Vite tự nạp
// lại mô-đun và một service worker chen giữa chỉ gây khó hiểu.
if (import.meta.env.PROD && "serviceWorker" in navigator) {
  void navigator.serviceWorker.register("/sw.js").catch(() => undefined);
}
