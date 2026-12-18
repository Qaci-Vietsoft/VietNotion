import { createRoot } from "react-dom/client";

import { App } from "./App";
import { applyAccent, applyTheme, storedAccent, storedTheme } from "./theme";
// Dáng vẻ sẵn có của BlockNote phải vào trước `styles.css`, để phần tùy biến của VietNotion
// (bảng màu, hai kiểu khối riêng, danh sách lệnh) đè lên được.
import "@blocknote/mantine/style.css";
// Be Vietnam Pro: thiết kế cho tiếng Việt (dấu chồng không đè dòng trên), tự lưu trữ để chạy
// được cả khi ngoại tuyến và trong ứng dụng máy tính. Trình duyệt chỉ tải phần chữ cần dùng.
import "@fontsource/be-vietnam-pro/400.css";
import "@fontsource/be-vietnam-pro/500.css";
import "@fontsource/be-vietnam-pro/600.css";
import "@fontsource/be-vietnam-pro/700.css";
import "@fontsource/be-vietnam-pro/800.css";
import "./styles.css";

// Đặt giao diện sáng/tối trước khi vẽ lần đầu, để không nháy màu.
applyTheme(storedTheme());
applyAccent(storedAccent());

const container = document.getElementById("root");
if (!container) throw new Error("Thiếu phần tử #root");
createRoot(container).render(<App />);

// Vỏ ứng dụng cho lúc mất mạng (`public/sw.js`). Chỉ ở bản dựng: lúc phát triển, Vite tự nạp
// lại mô-đun và một service worker chen giữa chỉ gây khó hiểu.
if (import.meta.env.PROD && "serviceWorker" in navigator) {
  void navigator.serviceWorker.register("/sw.js").catch(() => undefined);
}
