import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Automation, AutomationInput, DbColumn } from "../api";
import { AutomationPanel } from "./AutomationPanel";
import { describeRule, parseValue } from "./automationText";

afterEach(cleanup);

const columns: DbColumn[] = [
  { id: 1, name: "Trạng thái", kind: "select", required: false },
  { id: 2, name: "Người làm", kind: "text", required: false },
  { id: 3, name: "Hạn", kind: "date", required: false },
  { id: 4, name: "Thành tiền", kind: "formula", required: false, config: { expr: "1" } },
];
const members = [{ id: 7, subject: "dev:Bình", role: "member" as const }, { id: 8, subject: "dev:Chi", role: "member" as const }];

describe("mô tả và đổi giá trị", () => {
  it("mô tả luật bằng tiếng Việt, cả khi cột đã bị xoá", () => {
    const rule: AutomationInput = {
      name: "x",
      trigger: { type: "cell_changed", column: 1, to: "Xong" },
      actions: [{ type: "set_cell", column: 2, value: "Bình" }, { type: "set_cell", column: 3, value: "{today}" }, { type: "notify", user: 7 }, { type: "notify", person_column: 2 }],
    };
    expect(describeRule(rule, columns, members)).toBe(
      "Khi “Trạng thái” đổi thành “Xong” → đặt “Người làm” = Bình; đặt “Hạn” = ngày hôm nay; báo cho Bình; báo cho người có tên trong “Người làm”",
    );
    expect(describeRule({ name: "y", trigger: { type: "row_created" }, actions: [{ type: "set_cell", column: 99, value: 1 }] }, columns, members)).toBe(
      "Khi có hàng mới → đặt “cột đã xoá” = 1",
    );
  });

  it("giá trị gõ vào được ép đúng kiểu cột, sai thì từ chối", () => {
    expect(parseValue("number", "12.5")).toBe(12.5);
    expect(parseValue("number", "mười")).toBeUndefined();
    expect(parseValue("checkbox", "true")).toBe(true);
    expect(parseValue("date", "{today}")).toBe("{today}");
    expect(parseValue("date", "hôm qua")).toBeUndefined();
    expect(parseValue("text", "  Bình ")).toBe("Bình");
    expect(parseValue("text", "")).toBeUndefined();
  });
});

let rules: Automation[] = [];
const created: AutomationInput[] = [];
const patched: Array<[number, unknown]> = [];
vi.mock("../api", async (original) => {
  const real = await original<typeof import("../api")>();
  const fake = {
    automations: () => Promise.resolve({ automations: rules, limit: 20 }),
    members: () => Promise.resolve(members),
    createAutomation: (_t: number, rule: AutomationInput) => {
      created.push(rule);
      rules = [...rules, { ...rule, id: rules.length + 1, enabled: true, last_run_at: null, run_count: 0, last_error: null }];
      return Promise.resolve(rules.at(-1));
    },
    updateAutomation: (_t: number, id: number, change: unknown) => {
      patched.push([id, change]);
      return Promise.resolve(rules[0]);
    },
    deleteAutomation: () => Promise.resolve({ deleted: 1 }),
  };
  return { ...real, api: new Proxy(real.api, { get: (_t, key) => (fake as never)[key] ?? (real.api as never)[key] }) };
});

describe("Tự động hóa", () => {
  beforeEach(() => {
    rules = [];
    created.length = 0;
    patched.length = 0;
  });

  it("lập luật: khi Trạng thái đổi thành Xong thì giao cho Bình và báo cho Chi", async () => {
    render(<AutomationPanel table={1} workspace={1} columns={columns} onClose={vi.fn()} />);
    await screen.findByText("Chưa có luật nào.");
    fireEvent.change(screen.getByLabelText("Cột theo dõi"), { target: { value: "1" } });
    fireEvent.change(screen.getByLabelText("Giá trị mới"), { target: { value: "Xong" } });
    fireEvent.change(screen.getByLabelText("Cột đặt 1"), { target: { value: "2" } });
    fireEvent.change(screen.getByLabelText("Giá trị đặt 1"), { target: { value: "Bình" } });
    fireEvent.click(screen.getByText("＋ Thêm hành động"));
    fireEvent.change(screen.getByLabelText("Hành động 2"), { target: { value: "notify_user" } });
    fireEvent.change(screen.getByLabelText("Người nhận 2"), { target: { value: "8" } });
    fireEvent.change(screen.getByLabelText("Lời nhắn 2"), { target: { value: "Xong: {tiêu đề}" } });
    fireEvent.click(screen.getByText("Thêm luật", { selector: "button" }));
    await waitFor(() => expect(created).toHaveLength(1));
    expect(created[0].trigger).toEqual({ type: "cell_changed", column: 1, to: "Xong" });
    expect(created[0].actions).toEqual([
      { type: "set_cell", column: 2, value: "Bình" },
      { type: "notify", user: 8, message: "Xong: {tiêu đề}" },
    ]);
    expect((await screen.findAllByText(/Khi “Trạng thái” đổi thành “Xong”/)).length).toBeGreaterThan(0);
  });

  it("thiếu cột hoặc giá trị sai kiểu thì báo ngay, không gọi máy chủ", async () => {
    render(<AutomationPanel table={1} workspace={1} columns={columns} onClose={vi.fn()} />);
    await screen.findByText("Chưa có luật nào.");
    fireEvent.click(screen.getByText("Thêm luật", { selector: "button" }));
    expect(await screen.findByText("Chọn cột cần theo dõi.")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Khi nào"), { target: { value: "created" } });
    fireEvent.change(screen.getByLabelText("Cột đặt 1"), { target: { value: "3" } });
    fireEvent.change(screen.getByLabelText("Giá trị đặt 1"), { target: { value: "hôm qua" } });
    fireEvent.click(screen.getByText("Thêm luật", { selector: "button" }));
    expect(await screen.findByText(/cần chọn cột và giá trị hợp kiểu/)).toBeTruthy();
    expect(created).toHaveLength(0);
  });

  it("cột tính không chọn được làm cột theo dõi hay cột đặt; bật/tắt luật gọi đúng API", async () => {
    rules = [{ id: 5, name: "Luật cũ", enabled: true, trigger: { type: "row_created" }, actions: [{ type: "notify", user: 7 }], last_run_at: null, run_count: 3, last_error: "cột 9 không còn" }];
    render(<AutomationPanel table={1} workspace={1} columns={columns} onClose={vi.fn()} />);
    await screen.findByText("Luật cũ");
    expect(screen.queryByRole("option", { name: "Thành tiền" })).toBeNull();
    expect(screen.getByText(/Đã chạy 3 lần/)).toBeTruthy();
    expect(screen.getByText(/bị bỏ qua: cột 9 không còn/)).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Bật luật Luật cũ"));
    await waitFor(() => expect(patched).toEqual([[5, { enabled: false }]]));
  });
});
