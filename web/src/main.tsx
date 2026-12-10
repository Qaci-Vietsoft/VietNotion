import { createRoot } from "react-dom/client";

import { App } from "./App";
import "./styles.css";

const container = document.getElementById("root");
if (!container) throw new Error("Thiếu phần tử #root");
createRoot(container).render(<App />);
