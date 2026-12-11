import { createRoot } from "react-dom/client";

import { App } from "./App";
// Dáng vẻ sẵn có của BlockNote phải vào trước `styles.css`, để phần tùy biến của VietNotion
// (bảng màu, hai kiểu khối riêng, danh sách lệnh) đè lên được.
import "@blocknote/mantine/style.css";
import "./styles.css";

const container = document.getElementById("root");
if (!container) throw new Error("Thiếu phần tử #root");
createRoot(container).render(<App />);
