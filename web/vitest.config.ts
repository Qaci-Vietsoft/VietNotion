import { defineConfig } from "vitest/config";

/**
 * Cấu hình bài kiểm tách riêng khỏi `vite.config.ts`: `vitest` mang theo bản `vite` của nó,
 * nên trộn hai cấu hình vào một tệp làm hai bộ kiểu `vite` đụng nhau.
 */
export default defineConfig({
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.ts", "src/**/*.test.tsx"],
  },
});
