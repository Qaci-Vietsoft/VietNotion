import { api } from "./api";
import type { DraftBlock, ServerBlock } from "./editor/serialize";

/**
 * Ghi tài liệu đang soạn về chuỗi khối của máy chủ.
 *
 * Mục tiêu là **giữ định danh khối** khi người dùng chỉ sửa chữ: khối ở cùng vị trí và cùng
 * khối cha được sửa tại chỗ (`PATCH`), chỉ khối mới mới được tạo và chỉ khối đã mất mới bị bỏ.
 * Nhờ vậy liên kết tới khối, bình luận và lịch sử không bị đứt sau mỗi lần lưu.
 */

interface Flat {
  draft: DraftBlock;
  /** Chỉ số khối cha trong chính mảng này, `null` nếu là khối ngoài cùng. */
  parent: number | null;
}

function flatten(drafts: DraftBlock[], parent: number | null, out: Flat[]): Flat[] {
  for (const draft of drafts) {
    const index = out.length;
    out.push({ draft, parent });
    if (draft.children?.length) flatten(draft.children, index, out);
  }
  return out;
}

const byPosition = (a: ServerBlock, b: ServerBlock) =>
  a.position - b.position || a.id - b.id;

/** Khối đã lưu, xếp theo đúng thứ tự tài liệu: khối con nằm ngay sau khối cha. */
export function orderSaved(blocks: ServerBlock[]): ServerBlock[] {
  const ordered: ServerBlock[] = [];
  for (const top of blocks.filter((b) => b.parent_block_id === null).sort(byPosition)) {
    ordered.push(top);
    ordered.push(...blocks.filter((b) => b.parent_block_id === top.id).sort(byPosition));
  }
  return ordered;
}

function sameProps(left: unknown, right: unknown): boolean {
  return JSON.stringify(left ?? {}) === JSON.stringify(right ?? {});
}

export async function savePage(
  page: number,
  saved: ServerBlock[],
  drafts: DraftBlock[],
): Promise<ServerBlock[]> {
  const flat = flatten(drafts, null, []);
  const ordered = orderSaved(saved);
  const ids: Array<number | null> = [];
  const keep = new Set<number>();
  const lastAtParent = new Map<number | null, number | null>();

  for (let index = 0; index < flat.length; index += 1) {
    const { draft, parent } = flat[index];
    const parentId = parent === null ? null : ids[parent];
    const candidate = ordered[index];
    const reusable =
      candidate !== undefined &&
      (candidate.parent_block_id ?? null) === parentId &&
      !keep.has(candidate.id);

    if (reusable) {
      const unchanged =
        candidate.type === draft.type &&
        candidate.content === draft.content &&
        sameProps(candidate.props, draft.props);
      if (!unchanged) {
        await api.updateBlock(page, candidate.id, {
          type: draft.type,
          content: draft.content,
          props: draft.props,
        });
      }
      ids.push(candidate.id);
      keep.add(candidate.id);
      lastAtParent.set(parentId, candidate.id);
      continue;
    }

    const created = await api.createBlock(page, {
      ...draft,
      parent_block_id: parentId,
      after: lastAtParent.get(parentId) ?? null,
    });
    ids.push(created.id);
    keep.add(created.id);
    lastAtParent.set(parentId, created.id);
  }

  for (const block of ordered) {
    if (!keep.has(block.id)) await api.deleteBlock(page, block.id);
  }

  return api.blocks(page);
}
