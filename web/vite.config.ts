import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";

/** Bản dựng ghi thẳng vào thư mục tĩnh mà `vietnotion-server` đang phục vụ. */
const staticDir = fileURLToPath(
  new URL("../vietnotion/crates/server/static", import.meta.url),
);

export default defineConfig({
  plugins: [react()],
  build: {
    outDir: staticDir,
    emptyOutDir: true,
    assetsDir: "assets",
  },
  server: {
    port: 5173,
    proxy: {
      "/api": { target: "http://127.0.0.1:3000", changeOrigin: true },
    },
  },
});
