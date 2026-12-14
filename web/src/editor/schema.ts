import { BlockNoteSchema, defaultBlockSpecs } from "@blocknote/core";

import { Callout, MathBlock } from "./blocks";
import { DiagramBlock } from "./DiagramBlock";
import { EmbedBlock } from "./EmbedBlock";
import { CanvasBlock } from "./CanvasBlock";
import { HandwritingBlock } from "./HandwritingBlock";

/**
 * Lược đồ khối của VietNotion.
 *
 * Chỉ giữ những kiểu khối mà máy chủ nhận (`BLOCK_TYPES` trong
 * `crates/server/src/pages/blocks.rs`). Các khối sẵn có của BlockNote mà đợt MVP chưa làm —
 * `video`, `audio`, `file`, `pageBreak` — bị bỏ ra khỏi lược đồ, nên người dùng không tạo được
 * một khối mà lúc lưu máy chủ sẽ từ chối.
 *
 * Bảng đối chiếu kiểu khối (BlockNote → máy chủ) nằm ở `serialize.ts`.
 */

const {
  video: _video,
  audio: _audio,
  file: _file,
  pageBreak: _pageBreak,
  ...supportedDefaults
} = defaultBlockSpecs as typeof defaultBlockSpecs & Record<string, unknown>;

export const schema = BlockNoteSchema.create({
  blockSpecs: {
    ...supportedDefaults,
    // `createReactBlockSpec` trả về một hàm dựng, nên phải gọi để lấy đặc tả khối.
    math: MathBlock(),
    callout: Callout(),
    diagram: DiagramBlock(),
    handwriting: HandwritingBlock(),
    canvas: CanvasBlock(),
    embed: EmbedBlock(),
  },
});

export type VietNotionEditor = typeof schema.BlockNoteEditor;
export type VietNotionBlock = typeof schema.Block;
export type VietNotionPartialBlock = typeof schema.PartialBlock;
