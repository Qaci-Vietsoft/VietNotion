import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DraftBlock, ServerBlock } from "./editor/serialize";
import { savePage, SaveQueue, type IdMap } from "./pageSync";

/**
 * Lưu theo danh tính khối (lỗi đã gặp: bản cũ ghép theo vị trí, nên chèn một đoạn lên đầu trang
 * làm mọi khối phía dưới đổi id — nhận xét neo theo khối nhảy sang chỗ khác).
 *
 * Máy chủ giả giữ chuỗi khối trong bộ nhớ và làm đúng `first` / `after` như máy chủ thật, để mỗi
 * bài kiểm kiểm được cả lời gọi lẫn kết quả cuối.
 */

let blocks: ServerBlock[];
let nextId: number;
const calls: string[] = [];

function positionAfter(parent: number | null, after: number | null | undefined, first: boolean): number {
  const siblings = blocks.filter((b) => b.parent_block_id === parent).sort((a, b) => a.position - b.position);
  if (first) return (siblings[0]?.position ?? 1) - 1;
  if (after === null || after === undefined) return (siblings.at(-1)?.position ?? -1) + 1;
  const index = siblings.findIndex((b) => b.id === after);
  const next = siblings[index + 1];
  return next ? (siblings[index].position + next.position) / 2 : siblings[index].position + 1;
}

vi.mock("./api", () => ({
  api: {
    createBlock: vi.fn(async (_page: number, b: DraftBlock & { parent_block_id: number | null; after: number | null; first: boolean }) => {
      const created: ServerBlock = {
        id: nextId++, type: b.type, content: b.content, props: b.props, parent_block_id: b.parent_block_id,
        position: positionAfter(b.parent_block_id, b.after, b.first),
      };
      blocks.push(created);
      calls.push(`tạo ${created.id} "${b.content}"`);
      return created;
    }),
    updateBlock: vi.fn(async (_page: number, id: number, patch: Partial<DraftBlock>) => {
      const block = blocks.find((b) => b.id === id)!;
      Object.assign(block, { content: patch.content, type: patch.type, props: patch.props });
      calls.push(`sửa ${id}`);
      return block;
    }),
    moveBlock: vi.fn(async (_page: number, id: number, to: { parent_block_id: number | null; after: number | null; first: boolean }) => {
      const block = blocks.find((b) => b.id === id)!;
      block.position = positionAfter(to.parent_block_id, to.after, to.first);
      block.parent_block_id = to.parent_block_id;
      calls.push(`chuyển ${id}`);
      return block;
    }),
    deleteBlock: vi.fn(async (_page: number, id: number) => {
      blocks = blocks.filter((b) => b.id !== id);
      calls.push(`xoá ${id}`);
      return { removed: id };
    }),
    blocks: vi.fn(async () => [...blocks].sort((a, b) => a.position - b.position)),
  },
}));

const p = (content: string, local_id?: string): DraftBlock => ({ type: "paragraph", content, props: {}, local_id });
const contents = () => [...blocks].sort((a, b) => a.position - b.position).map((b) => `${b.id}:${b.content}`);

describe("Lưu trang theo danh tính khối", () => {
  beforeEach(() => {
    calls.length = 0;
    nextId = 10;
    blocks = [
      { id: 1, type: "paragraph", content: "Mục tiêu", props: {}, parent_block_id: null, position: 0 },
      { id: 2, type: "paragraph", content: "Ngân sách", props: {}, parent_block_id: null, position: 1 },
    ];
  });

  it("chen_len_dau_trang_khong_doi_id_khoi_phia_duoi", async () => {
    await savePage(1, [...blocks], [p("Mở đầu", "moi-1"), p("Mục tiêu", "1"), p("Ngân sách", "2")]);
    expect(calls).toEqual(['tạo 10 "Mở đầu"']);
    expect(contents()).toEqual(["10:Mở đầu", "1:Mục tiêu", "2:Ngân sách"]);
  });

  it("sua_chu_chi_sua_dung_khoi_do", async () => {
    await savePage(1, [...blocks], [p("Mục tiêu", "1"), p("Ngân sách 2027", "2")]);
    expect(calls).toEqual(["sửa 2"]);
  });

  it("xoa_khoi_chi_xoa_dung_khoi_do", async () => {
    await savePage(1, [...blocks], [p("Ngân sách", "2")]);
    expect(calls).toEqual(["xoá 1"]);
    expect(contents()).toEqual(["2:Ngân sách"]);
  });

  it("doi_cho_hai_khoi_la_chuyen_chu_khong_ghi_de", async () => {
    await savePage(1, [...blocks], [p("Ngân sách", "2"), p("Mục tiêu", "1")]);
    expect(calls).toEqual(["chuyển 2"]);
    expect(contents()).toEqual(["2:Ngân sách", "1:Mục tiêu"]);
  });

  it("khoi_vua_go_luu_lan_hai_khong_bi_tao_lai", async () => {
    const known: IdMap = new Map();
    const saved = await savePage(1, [...blocks], [p("Mục tiêu", "1"), p("Ngân sách", "2"), p("Rủi ro", "uuid-a")], known);
    expect(calls).toEqual(['tạo 10 "Rủi ro"']);
    calls.length = 0;
    // Lần tự lưu sau: khối "Rủi ro" vẫn mang id ngẫu nhiên của BlockNote, phải nhận ra là khối 10.
    await savePage(1, saved, [p("Mục tiêu", "1"), p("Ngân sách", "2"), p("Rủi ro cao", "uuid-a")], known);
    expect(calls).toEqual(["sửa 10"]);
  });

  it("hang_bang_sau_hang_dau_dung_lai_khoi_cu", async () => {
    blocks = [
      { id: 5, type: "table", content: "| A | B |", props: { row: 0 }, parent_block_id: null, position: 0 },
      { id: 6, type: "table", content: "| --- | --- |", props: { separator: true }, parent_block_id: null, position: 1 },
      { id: 7, type: "table", content: "| 1 | 2 |", props: { row: 1 }, parent_block_id: null, position: 2 },
    ];
    const row = (content: string, props: Record<string, unknown>, local_id?: string): DraftBlock => ({ type: "table", content, props, local_id });
    await savePage(1, [...blocks], [
      p("Bảng chi phí", "moi"),
      row("| A | B |", { row: 0 }, "5"),
      row("| --- | --- |", { separator: true }),
      row("| 1 | 3 |", { row: 1 }),
    ]);
    expect(calls).toEqual(['tạo 10 "Bảng chi phí"', "sửa 7"]);
  });
});

describe("Hai người cùng mở một trang", () => {
  beforeEach(() => {
    calls.length = 0;
    nextId = 10;
    blocks = [
      { id: 1, type: "paragraph", content: "Mục tiêu", props: {}, parent_block_id: null, position: 0 },
      { id: 2, type: "paragraph", content: "Ngân sách", props: {}, parent_block_id: null, position: 1 },
    ];
  });

  it("lan_luu_cua_binh_khong_xoa_doan_an_vua_them_va_khong_doi_nguoc_chu_an_vua_sua", async () => {
    // Bình mở trang: mốc là hai khối như trên.
    const binhBase = [...blocks].map((b) => ({ ...b }));
    // An thêm một đoạn và sửa "Ngân sách" (lưu thẳng vào máy chủ).
    blocks.push({ id: 3, type: "paragraph", content: "Đoạn của An", props: {}, parent_block_id: null, position: 2 });
    blocks.find((b) => b.id === 2)!.content = "Ngân sách 2027";

    // Bình (chưa thấy thay đổi của An) sửa "Mục tiêu" rồi tự lưu, hai lần liền.
    const known: IdMap = new Map();
    const draft = [p("Mục tiêu quý một", "1"), p("Ngân sách", "2")];
    const after = await savePage(1, binhBase, draft, known);
    await savePage(1, after, draft, known);

    expect(contents()).toEqual(["1:Mục tiêu quý một", "2:Ngân sách 2027", "3:Đoạn của An"]);
    expect(calls).not.toContain("xoá 3");
    expect(calls.filter((c) => c === "sửa 2")).toHaveLength(0);
  });

  it("nguoi_khac_vua_xoa_khoi_minh_dang_sua_thi_giu_chu_cua_minh", async () => {
    const base = [...blocks].map((b) => ({ ...b }));
    blocks = blocks.filter((b) => b.id !== 2);
    const { api } = await import("./api");
    vi.mocked(api.updateBlock).mockRejectedValueOnce(Object.assign(new Error("Không tìm thấy"), { status: 404 }));
    await savePage(1, base, [p("Mục tiêu", "1"), p("Ngân sách đã sửa", "2")], new Map());
    expect(contents().map((c) => c.split(":")[1])).toEqual(["Mục tiêu", "Ngân sách đã sửa"]);
  });
});

/**
 * VN_04: chữ và hàng bảng tự nhân đôi. Mạng chậm làm lần lưu sau bắt đầu khi lần trước chưa xong;
 * cả hai đọc cùng mốc cũ và cùng bảng id chưa biết khối vừa tạo, nên cả hai cùng tạo khối.
 */
describe("Hai lần lưu chồng nhau (VN_04)", () => {
  beforeEach(() => {
    calls.length = 0;
    nextId = 10;
    blocks = [{ id: 1, type: "paragraph", content: "Dòng 1", props: {}, parent_block_id: null, position: 0 }];
  });

  /** Một trang đang soạn như `PageEditor`: mốc đã lưu, bảng id, và khung soạn thảo. */
  function page() {
    const state = { saved: [...blocks], known: new Map() as IdMap, doc: [p("Dòng 1", "1")] };
    const flush = async () => {
      state.saved = await savePage(1, state.saved, state.doc, state.known);
    };
    return { state, flush };
  }

  it("luu_chong_nhau_khong_qua_hang_doi_thi_nhan_doi_khoi", async () => {
    // Chứng minh bài kiểm bắt đúng lỗi: không xếp hàng thì khối mới bị tạo hai lần.
    const { state, flush } = page();
    state.doc = [p("Dòng 1", "1"), p("Dòng 2", "moi-2")];
    const first = flush();
    state.doc = [p("Dòng 1", "1"), p("Dòng 2", "moi-2"), p("Dòng 3", "moi-3")];
    const second = flush();
    await Promise.all([first, second]);
    expect(contents().filter((c) => c.endsWith("Dòng 2"))).toHaveLength(2);
  });

  it("qua_hang_doi_thi_moi_khoi_chi_tao_mot_lan", async () => {
    const { state, flush } = page();
    const queue = new SaveQueue();
    state.doc = [p("Dòng 1", "1"), p("Dòng 2", "moi-2")];
    const first = queue.run(flush);
    // Người dùng gõ thêm trong lúc lần lưu đầu chưa xong, rồi hẹn giờ lưu lại nổ hai lần.
    state.doc = [p("Dòng 1", "1"), p("Dòng 2", "moi-2"), p("Dòng 3", "moi-3")];
    void queue.run(flush);
    void queue.run(flush);
    await first;
    await vi.waitFor(() => expect(queue.busy).toBe(false));
    expect(contents()).toEqual(["1:Dòng 1", "10:Dòng 2", "11:Dòng 3"]);
    expect(calls.filter((c) => c.startsWith("tạo"))).toEqual(['tạo 10 "Dòng 2"', 'tạo 11 "Dòng 3"']);
  });

  it("hang_doi_chay_lai_dung_mot_lan_roi_bao_het_viec", async () => {
    const order: string[] = [];
    const queue = new SaveQueue(() => order.push("rảnh"));
    let release!: () => void;
    const slow = () => new Promise<void>((resolve) => (release = () => (order.push("lần 1"), resolve())));
    const first = queue.run(slow);
    void queue.run(async () => void order.push("lần 2"));
    void queue.run(async () => void order.push("lần 3"));
    expect(queue.busy).toBe(true);
    release();
    await first;
    await vi.waitFor(() => expect(order).toEqual(["lần 1", "lần 3", "rảnh"]));
  });
});
