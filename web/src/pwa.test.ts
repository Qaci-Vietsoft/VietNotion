import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const root = resolve(__dirname, "..");
const manifest = JSON.parse(readFileSync(resolve(root, "public/manifest.webmanifest"), "utf8"));
const html = readFileSync(resolve(root, "index.html"), "utf8");

describe("PWA: điều kiện cài VietNotion", () => {
  it("manifest đủ trường Chrome đòi", () => {
    expect(manifest.name).toBeTruthy();
    expect(manifest.short_name).toBeTruthy();
    expect(manifest.start_url).toBe("/");
    expect(manifest.display).toBe("standalone");
    expect(manifest.theme_color).toMatch(/^#[0-9a-f]{6}$/i);
    expect(manifest.background_color).toMatch(/^#[0-9a-f]{6}$/i);
  });

  it("có biểu tượng 192/512 và maskable, tệp tồn tại", () => {
    const icons = manifest.icons as { src: string; sizes: string; purpose?: string }[];
    for (const size of ["192x192", "512x512"]) {
      expect(icons.some((i) => i.sizes === size && (i.purpose ?? "any") === "any")).toBe(true);
      expect(icons.some((i) => i.sizes === size && i.purpose === "maskable")).toBe(true);
    }
    for (const icon of icons) expect(existsSync(resolve(root, "public", icon.src.slice(1)))).toBe(true);
  });

  it("index.html nối manifest và thẻ Safari iOS", () => {
    expect(html).toContain('rel="manifest" href="/manifest.webmanifest"');
    expect(html).toContain('name="apple-mobile-web-app-capable" content="yes"');
    const touch = /rel="apple-touch-icon" href="([^"]+)"/.exec(html);
    expect(touch).not.toBeNull();
    expect(existsSync(resolve(root, "public", touch![1].slice(1)))).toBe(true);
  });

  it("service worker có trình xử lý fetch", () => {
    expect(readFileSync(resolve(root, "public/sw.js"), "utf8")).toContain('addEventListener("fetch"');
  });
});
