import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ApiToken, WebhookInfo } from "../api";
import { bookmarkletCode, mcpCommand, mcpConfig } from "./bookmarklet";
import { IntegrationsPanel } from "./IntegrationsPanel";

afterEach(cleanup);

describe("bookmarklet", () => {
  /** Chạy mã bookmarklet với một trình duyệt giả, trả về yêu cầu nó gửi và thông báo nó hiện. */
  async function run(code: string, page: { selection: string; body: string; title: string; href: string }, status = 200) {
    const decoded = decodeURIComponent(code.replace(/^javascript:/, ""));
    const sent: Array<{ url: string; init: RequestInit }> = [];
    const alerts: string[] = [];
    const fetchStub = async (url: string, init: RequestInit) => {
      sent.push({ url, init });
      return { ok: status === 200, status, json: async () => ({ title: page.title }) };
    };
    const documentStub = { title: page.title, querySelector: () => ({ innerText: page.body }), body: { innerText: page.body } };
    // eslint-disable-next-line @typescript-eslint/no-implied-eval
    const fn = new Function("window", "document", "location", "fetch", "alert", `return ${decoded}`);
    await fn({ getSelection: () => ({ toString: () => page.selection }) }, documentStub, { href: page.href }, fetchStub, (m: string) => alerts.push(m));
    return { sent, alerts };
  }
  const page = { selection: "", body: "Nội dung bài viết", title: "Bài hay", href: "https://example.com/a" };

  it("gửi tiêu đề, địa chỉ và chữ tới /api/clip kèm token", async () => {
    const { sent, alerts } = await run(bookmarkletCode("https://app.test", "vnt_abc", 3), page);
    expect(sent).toHaveLength(1);
    expect(sent[0].url).toBe("https://app.test/api/clip");
    expect((sent[0].init.headers as Record<string, string>).authorization).toBe("Bearer vnt_abc");
    expect(JSON.parse(sent[0].init.body as string)).toEqual({ workspace_id: 3, title: "Bài hay", url: "https://example.com/a", markdown: "Nội dung bài viết" });
    expect(alerts[0]).toContain("Đã lưu");
  });

  it("ưu tiên phần đang bôi đen, và báo lỗi khi máy chủ từ chối", async () => {
    const { sent, alerts } = await run(bookmarkletCode("https://app.test", "vnt_abc", 1), { ...page, selection: "Chỉ đoạn này" }, 403);
    expect(JSON.parse(sent[0].init.body as string).markdown).toBe("Chỉ đoạn này");
    expect(alerts[0]).toContain("403");
  });

  it("một token chứa ký tự lạ không phá được mã bookmarklet", async () => {
    const hostile = 'x"});alert(1);("';
    const { sent } = await run(bookmarkletCode("https://app.test", hostile, 1), page);
    expect((sent[0].init.headers as Record<string, string>).authorization).toBe(`Bearer ${hostile}`);
  });

  it("cấu hình MCP trỏ đúng địa chỉ và là JSON hợp lệ", () => {
    expect(mcpCommand("https://app.test")).toContain("https://app.test/api/mcp");
    expect(JSON.parse(mcpConfig("https://app.test")).mcpServers.vietnotion.url).toBe("https://app.test/api/mcp");
  });
});

let tokens: ApiToken[] = [];
let hooks: WebhookInfo[] = [];
const created: Array<[string, string]> = [];
const revoked: number[] = [];
const hookCreated: Array<[string, string[]]> = [];

vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    apiTokens: () => Promise.resolve({ tokens }),
    createApiToken: (name: string, scope: string) => {
      created.push([name, scope]);
      tokens = [{ id: tokens.length + 1, name, scope: scope as "read", prefix: "vnt_ab12" }, ...tokens];
      return Promise.resolve({ ...tokens[0], token: "vnt_" + "a".repeat(64) });
    },
    revokeApiToken: (id: number) => {
      revoked.push(id);
      tokens = tokens.filter((t) => t.id !== id);
      return Promise.resolve({ revoked: id });
    },
    webhooks: () => Promise.resolve({ webhooks: hooks, events: ["edit", "share", "ping"], limit: 10 }),
    createWebhook: (_w: number, url: string, events: string[]) => {
      hookCreated.push([url, events]);
      return Promise.resolve({ id: 1, url, secret: "whsec_" + "b".repeat(64) });
    },
    deleteWebhook: () => Promise.resolve({ deleted: 1 }),
    testWebhook: () => Promise.resolve({ ok: false, status: 500, error: "bên nhận trả 500" }),
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

describe("Tích hợp", () => {
  beforeEach(() => {
    tokens = [];
    hooks = [];
    created.length = 0;
    revoked.length = 0;
    hookCreated.length = 0;
  });

  it("tạo token: hiện đầy đủ một lần để chép, danh sách chỉ còn tiền tố", async () => {
    render(<IntegrationsPanel workspace={1} isAdmin={false} onClose={vi.fn()} />);
    fireEvent.change(await screen.findByLabelText("Tên token"), { target: { value: "Claude Desktop" } });
    fireEvent.change(screen.getByLabelText("Quyền của token"), { target: { value: "write" } });
    fireEvent.click(screen.getByText("Tạo token"));
    await screen.findByText(/sẽ không hiện lại/);
    expect(screen.getByText(/^vnt_a{64}$/)).toBeTruthy();
    expect(created).toEqual([["Claude Desktop", "write"]]);
    expect(screen.getByText("vnt_ab12…")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Thu hồi token Claude Desktop"));
    await screen.findByText("Chưa có token nào.");
    expect(revoked).toEqual([1]);
  });

  it("người không phải quản trị không thấy tab Webhook", async () => {
    render(<IntegrationsPanel workspace={1} isAdmin={false} onClose={vi.fn()} />);
    await screen.findByText("Token API", { selector: "button" });
    expect(screen.queryByText("Webhook", { selector: "button" })).toBeNull();
  });

  it("quản trị thêm webhook với sự kiện đã chọn, bí mật hiện một lần, gửi thử báo lỗi của bên nhận", async () => {
    hooks = [{ id: 1, url: "https://example.com/h", events: ["edit"], active: true, last_status: null, last_error: null, last_delivery_at: null, consecutive_failures: 0 }];
    render(<IntegrationsPanel workspace={1} isAdmin onClose={vi.fn()} />);
    fireEvent.click(await screen.findByText("Webhook", { selector: "button" }));
    fireEvent.change(await screen.findByLabelText("Địa chỉ webhook"), { target: { value: "https://example.com/new" } });
    fireEvent.click(await screen.findByLabelText("share"));
    fireEvent.click(screen.getByText("Thêm webhook"));
    await screen.findByText(/Bí mật ký/);
    expect(hookCreated).toEqual([["https://example.com/new", ["share"]]]);
    // `ping` không phải sự kiện để đăng ký.
    expect(screen.queryByLabelText("ping")).toBeNull();
    fireEvent.click(screen.getByText("Gửi thử"));
    await waitFor(() => expect(screen.getByText(/Thất bại: bên nhận trả 500/)).toBeTruthy());
  });
});
