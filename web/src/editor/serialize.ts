import { parseScene } from "./CanvasBlock";
import { parseFiles as parseFileMap } from "./canvas/images";
import { parseStrokes } from "./HandwritingBlock";
import { parseInlineStyles, type StyledText } from "./markdown";

/**
 * Chuyển đổi hai chiều giữa tài liệu BlockNote và chuỗi khối của máy chủ.
 *
 * Quy ước quan trọng: `page_blocks.content` giữ **một dòng Markdown nhẹ** (`# Tiêu đề`,
 * `- Mục một`, `| a | b |`), đúng như `crates/server/src/search_data/blocks.rs` đọc. Nhờ vậy
 * xuất Markdown/HTML/PDF và tìm kiếm thấy đúng nội dung mà không cần thêm cột nào. Máy chủ
 * không đổi khi đổi trình soạn thảo, nên hình dạng ở đây cũng không được đổi.
 *
 * Bảng đối chiếu kiểu khối:
 *
 * | BlockNote          | máy chủ         |
 * |--------------------|-----------------|
 * | `paragraph`        | `paragraph`     |
 * | `heading`          | `heading`       |
 * | `bulletListItem`   | `bulleted_list` |
 * | `numberedListItem` | `numbered_list` |
 * | `checkListItem`    | `todo`          |
 * | `toggleListItem`   | `toggle`        |
 * | `quote`            | `quote`         |
 * | `codeBlock`        | `code`          |
 * | `math`             | `math`          |
 * | `callout`          | `callout`       |
 * | `diagram`          | `diagram`       |
 * | `handwriting`      | `handwriting`   |
 * | `image`            | `image`         |
 * | `embed`            | `embed`         |
 * | `divider`          | `divider`       |
 * | `table`            | `table` (mỗi hàng một khối) |
 *
 * Dấu nhấn mạnh trong dòng: `**đậm**`, `*nghiêng*`, `` `mã` ``, `~~gạch ngang~~`, `<u>gạch chân</u>`
 * và `<span data-text-color="red" data-background-color="yellow">màu</span>` (dạng HTML trong
 * Markdown). Giới hạn đã biết: liên kết chỉ giữ phần chữ; đậm cùng nghiêng một lúc chưa giữ được.
 */

export interface ServerBlock {
  id: number;
  type: string;
  content: string;
  props: Record<string, unknown>;
  parent_block_id: number | null;
  position: number;
}

/** Một khối sắp được ghi: chưa có định danh, có thể mang theo khối con. */
export interface DraftBlock {
  /**
   * Id BlockNote của khối. Khối nạp từ máy chủ mang id máy chủ dạng chuỗi số; khối vừa gõ mang
   * id ngẫu nhiên và được `savePage` ghép với id máy chủ sau lần lưu đầu. Nhờ vậy lưu theo danh
   * tính chứ không theo vị trí: chèn một đoạn lên đầu trang không làm mọi khối phía dưới đổi id —
   * nhận xét neo theo khối và lịch sử phiên bản đều dựa vào id đó.
   */
  local_id?: string;
  type: string;
  content: string;
  props: Record<string, unknown>;
  children?: DraftBlock[];
}

/**
 * Hình dạng khối BlockNote mà bộ chuyển đổi cần đọc.
 *
 * Cố ý khai báo lỏng thay vì dùng kiểu sinh ra từ lược đồ: bộ chuyển đổi chỉ đọc bốn trường, và
 * khai báo lỏng giúp bài kiểm dựng được khối bằng tay mà không phải dựng cả lược đồ.
 */
export interface EditorBlock {
  /** Id của BlockNote. Khối nạp từ máy chủ mang id máy chủ (chuỗi số) để lần lưu sau nhận ra nó. */
  id?: string;
  type: string;
  props?: Record<string, unknown>;
  content?: unknown;
  children?: EditorBlock[];
}

interface TableCell {
  content?: unknown;
  props?: Record<string, unknown>;
}

interface TableContent {
  type: "tableContent";
  headerRows?: number;
  rows: Array<{ cells: Array<TableCell | unknown> }>;
}

function isTableContent(value: unknown): value is TableContent {
  return (
    typeof value === "object" &&
    value !== null &&
    (value as { type?: unknown }).type === "tableContent"
  );
}

/** Thuộc tính màu chữ/màu nền của một đoạn chữ, `""` nếu để màu mặc định. */
function colorAttrs(styles: Record<string, unknown>): string {
  const attrs: string[] = [];
  for (const [style, attr] of [
    ["textColor", "data-text-color"],
    ["backgroundColor", "data-background-color"],
  ] as const) {
    const value = styles[style];
    if (typeof value === "string" && /^[a-z]+$/.test(value) && value !== "default") {
      attrs.push(`${attr}="${value}"`);
    }
  }
  return attrs.join(" ");
}

/** Nội dung inline của BlockNote → một dòng Markdown nhẹ. */
function inlineToMarkdown(content: unknown): string {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .map((node) => {
      const item = node as {
        type?: string;
        text?: string;
        href?: string;
        content?: unknown;
        styles?: Record<string, unknown>;
      };
      // Liên kết mang nội dung lồng bên trong; chỉ giữ phần chữ (xem "Giới hạn đã biết").
      if (item.type === "link") return inlineToMarkdown(item.content);
      const text = item.text ?? "";
      const styles = item.styles ?? {};
      let out = text;
      if (styles.code) {
        out = `\`${out}\``;
      } else {
        if (styles.bold) out = `**${out}**`;
        if (styles.italic) out = `*${out}*`;
      }
      // Ba loại sau bọc ngoài cùng, bằng dấu không trùng với `*` nên đọc lại không nhầm.
      if (styles.strike) out = `~~${out}~~`;
      if (styles.underline) out = `<u>${out}</u>`;
      const color = colorAttrs(styles);
      if (color) out = `<span ${color}>${out}</span>`;
      return out;
    })
    .join("");
}

/** Chữ thuần của nội dung inline, không kèm dấu nhấn mạnh. */
function plainText(content: unknown): string {
  if (typeof content === "string") return content;
  if (!Array.isArray(content)) return "";
  return content
    .map((node) => {
      const item = node as { text?: string; content?: unknown };
      return item.text ?? plainText(item.content);
    })
    .join("");
}

/** Một khối bảng của BlockNote → một khối máy chủ cho mỗi hàng, cộng hàng gạch nếu có tiêu đề. */
function tableBlocks(content: TableContent): DraftBlock[] {
  const blocks: DraftBlock[] = [];
  const headerRows = content.headerRows ?? 0;
  content.rows.forEach((row, index) => {
    const cells = (row.cells ?? []).map((cell) => {
      const inner = (cell as TableCell)?.content ?? cell;
      return inlineToMarkdown(inner).replace(/\|/g, "\\|");
    });
    blocks.push({
      type: "table",
      content: `| ${cells.join(" | ")} |`,
      props: { row: index },
    });
    if (headerRows > 0 && index === headerRows - 1) {
      blocks.push({
        type: "table",
        content: `| ${cells.map(() => "---").join(" | ")} |`,
        props: { separator: true },
      });
    }
  });
  return blocks;
}

/** Định danh tệp trong `/api/attachments/<id>`, hoặc chuỗi rỗng nếu chưa trỏ tới kho tệp. */
export function attachmentOf(url: string): string {
  return /^\/api\/attachments\/([^/?#]+)/.exec(url)?.[1] ?? "";
}

/** Tài liệu BlockNote → chuỗi khối phẳng (khối con nằm trong `children`). */
/** Chiều cao khung người dùng đã kéo; không phải số hợp lệ thì không lưu (khung dùng mặc định). */
function heightProp(value: unknown): { height?: number } {
  const height = Number(value);
  return Number.isFinite(height) && height > 0 ? { height: Math.round(height) } : {};
}

export function docToBlocks(document: EditorBlock[]): DraftBlock[] {
  const blocks: DraftBlock[] = [];

  for (const block of document) {
    const props = block.props ?? {};
    const children = block.children?.length ? docToBlocks(block.children) : undefined;
    const withChildren = (draft: DraftBlock): DraftBlock => ({
      ...draft,
      ...(children ? { children } : {}),
      ...(block.id ? { local_id: block.id } : {}),
    });

    switch (block.type) {
      case "heading": {
        const level = Number(props.level ?? 1);
        // `isToggleable` là của BlockNote; máy chủ giữ hộ trong props để đi và về không mất.
        const toggleable = Boolean(props.isToggleable);
        blocks.push(
          withChildren({
            type: "heading",
            content: `${"#".repeat(level)} ${inlineToMarkdown(block.content)}`,
            props: toggleable ? { level, toggleable: true } : { level },
          }),
        );
        break;
      }
      case "bulletListItem": {
        blocks.push(
          withChildren({
            type: "bulleted_list",
            content: `- ${inlineToMarkdown(block.content)}`,
            props: {},
          }),
        );
        break;
      }
      case "numberedListItem": {
        blocks.push(
          withChildren({
            type: "numbered_list",
            content: `- ${inlineToMarkdown(block.content)}`,
            props: { index: Number(props.start ?? 1) },
          }),
        );
        break;
      }
      case "checkListItem": {
        blocks.push(
          withChildren({
            type: "todo",
            content: `- ${inlineToMarkdown(block.content)}`,
            props: { checked: Boolean(props.checked) },
          }),
        );
        break;
      }
      case "toggleListItem": {
        blocks.push(
          withChildren({
            type: "toggle",
            content: inlineToMarkdown(block.content),
            props: { collapsed: false },
          }),
        );
        break;
      }
      case "quote": {
        blocks.push(
          withChildren({
            type: "quote",
            content: `> ${inlineToMarkdown(block.content)}`,
            props: {},
          }),
        );
        break;
      }
      case "codeBlock": {
        blocks.push(
          withChildren({
            type: "code",
            content: plainText(block.content),
            props: { language: (props.language as string) || "plain" },
          }),
        );
        break;
      }
      case "math": {
        blocks.push(withChildren({ type: "math", content: plainText(block.content), props: {} }));
        break;
      }
      case "diagram": {
        blocks.push(
          withChildren({
            type: "diagram",
            content: plainText(block.content),
            props: { engine: (props.engine as string) || "mermaid" },
          }),
        );
        break;
      }
      case "handwriting": {
        // Khối viết tay không có chữ, nên `content` mang một câu mô tả để bản xuất và tìm
        // kiếm có cái mà hiện; nét vẽ nằm ở `props.strokes`.
        // Có chú thích thì `content` là chú thích: tìm kiếm, hỏi đáp và bản xuất đọc được khung
        // viết tay theo đúng điều người viết muốn nói, thay vì một câu cố định.
        const strokes = parseStrokes(props.strokes);
        const caption = ((props.caption as string) ?? "").trim();
        blocks.push(
          withChildren({
            type: "handwriting",
            content: caption || `Ghi chép viết tay (${strokes.length} nét)`,
            props: { strokes, caption, ...heightProp(props.height) },
          }),
        );
        break;
      }
      case "canvas": {
        // Bảng vẽ không có chữ: `content` là chú thích (tìm kiếm và AI đọc được) hoặc một câu mô tả.
        const scene = parseScene(props.scene);
        const caption = ((props.caption as string) ?? "").trim();
        blocks.push(
          withChildren({
            type: "canvas",
            content: caption || `Bảng vẽ tự do (${scene.length} đối tượng)`,
            props: { scene, preview: (props.preview as string) ?? "", caption, files: parseFileMap(props.files), ...heightProp(props.height) },
          }),
        );
        break;
      }
      case "embed": {
        // Khối chưa dán địa chỉ thì không lưu (máy chủ từ chối địa chỉ rỗng), như khối ảnh trống.
        const url = ((props.url as string) ?? "").trim();
        if (!url) break;
        const title = ((props.title as string) ?? "").trim();
        blocks.push(withChildren({ type: "embed", content: title || url, props: { url, title, ...heightProp(props.height) } }));
        break;
      }
      case "callout": {
        blocks.push(
          withChildren({
            type: "callout",
            content: inlineToMarkdown(block.content),
            props: { level: (props.level as string) ?? "note" },
          }),
        );
        break;
      }
      case "image": {
        const attachment = attachmentOf((props.url as string) ?? "");
        // Máy chủ từ chối khối ảnh chưa trỏ tới kho tệp, nên khối trống thì không lưu.
        if (!attachment) break;
        const alt = (props.caption as string) ?? "";
        blocks.push(
          withChildren({
            type: "image",
            content: `![${alt}](/api/attachments/${attachment})`,
            props: { attachment, alt },
          }),
        );
        break;
      }
      case "divider": {
        blocks.push(withChildren({ type: "divider", content: "---", props: {} }));
        break;
      }
      case "table": {
        if (isTableContent(block.content)) {
          // Một bảng BlockNote = nhiều khối máy chủ (mỗi hàng một khối): id đi theo hàng đầu.
          const rows = tableBlocks(block.content);
          if (rows.length && block.id) rows[0] = { ...rows[0], local_id: block.id };
          blocks.push(...rows);
        }
        break;
      }
      default: {
        blocks.push(
          withChildren({
            type: "paragraph",
            content: inlineToMarkdown(block.content),
            props: {},
          }),
        );
      }
    }
  }

  return blocks;
}

function stripPrefix(content: string, prefix: RegExp): string {
  return content.replace(prefix, "");
}

function inline(text: string): StyledText[] {
  return parseInlineStyles(text);
}

const SEPARATOR_ROW = /^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/;

function cellsOf(content: string): string[] {
  return content
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((cell) => cell.trim().replace(/\\\|/g, "|"));
}

/**
 * Chuỗi khối của máy chủ → tài liệu BlockNote.
 *
 * Tách khỏi [`blocksToDoc`] vì chỉ tài liệu rỗng ở **cấp ngoài cùng** mới cần một đoạn văn
 * trống; danh sách khối con rỗng thì phải là rỗng. Trộn hai việc này lại thì mỗi khối không có
 * con lại mọc thêm một đoạn văn trống sau mỗi vòng đi–về.
 */
function convert(blocks: ServerBlock[]): EditorBlock[] {
  const byPosition = (a: ServerBlock, b: ServerBlock) =>
    a.position - b.position || a.id - b.id;
  const roots = blocks.filter((block) => block.parent_block_id === null).sort(byPosition);
  const childrenOf = (id: number) =>
    blocks.filter((block) => block.parent_block_id === id).sort(byPosition);

  const document: EditorBlock[] = [];
  let index = 0;

  /** Khối con của một khối, đọc lại bằng chính hàm này. */
  const nested = (block: ServerBlock): EditorBlock[] =>
    convert(childrenOf(block.id).map((child) => ({ ...child, parent_block_id: null })));

  const withChildren = (block: ServerBlock, built: EditorBlock): EditorBlock => {
    const children = nested(block);
    const identified = { ...built, id: String(block.id) };
    return children.length ? { ...identified, children } : identified;
  };

  while (index < roots.length) {
    const block = roots[index];
    switch (block.type) {
      case "heading": {
        const level = Number(block.props?.level ?? 1);
        document.push(
          withChildren(block, {
            type: "heading",
            props: {
              level,
              ...(block.props?.toggleable ? { isToggleable: true } : {}),
            },
            content: inline(stripPrefix(block.content, /^#{1,6}\s*/)),
          }),
        );
        index += 1;
        break;
      }
      case "bulleted_list": {
        document.push(
          withChildren(block, {
            type: "bulletListItem",
            content: inline(stripPrefix(block.content, /^-\s*/)),
          }),
        );
        index += 1;
        break;
      }
      case "numbered_list": {
        document.push(
          withChildren(block, {
            type: "numberedListItem",
            content: inline(stripPrefix(block.content, /^-\s*/)),
          }),
        );
        index += 1;
        break;
      }
      case "todo": {
        document.push(
          withChildren(block, {
            type: "checkListItem",
            props: { checked: Boolean(block.props?.checked) },
            content: inline(stripPrefix(block.content, /^-\s*/)),
          }),
        );
        index += 1;
        break;
      }
      case "toggle": {
        document.push(
          withChildren(block, {
            type: "toggleListItem",
            content: inline(block.content),
          }),
        );
        index += 1;
        break;
      }
      case "quote": {
        document.push(
          withChildren(block, {
            type: "quote",
            content: inline(
              block.content
                .split("\n")
                .map((line) => stripPrefix(line, /^>\s*/))
                .join(" "),
            ),
          }),
        );
        index += 1;
        break;
      }
      case "code": {
        document.push(
          withChildren(block, {
            type: "codeBlock",
            props: { language: (block.props?.language as string) ?? "plain" },
            content: block.content ? [{ type: "text", text: block.content, styles: {} }] : [],
          }),
        );
        index += 1;
        break;
      }
      case "math": {
        document.push(
          withChildren(block, {
            type: "math",
            content: block.content ? [{ type: "text", text: block.content, styles: {} }] : [],
          }),
        );
        index += 1;
        break;
      }
      case "diagram": {
        document.push(
          withChildren(block, {
            type: "diagram",
            props: {
              engine: (block.props?.engine as string) ?? "mermaid",
              disabled: Boolean(block.props?.disabled),
            },
            content: block.content ? [{ type: "text", text: block.content, styles: {} }] : [],
          }),
        );
        index += 1;
        break;
      }
      case "handwriting": {
        document.push(
          withChildren(block, {
            type: "handwriting",
            props: {
              strokes: JSON.stringify(block.props?.strokes ?? []),
              caption: (block.props?.caption as string) ?? "",
              ...heightProp(block.props?.height),
            },
          }),
        );
        index += 1;
        break;
      }
      case "canvas": {
        document.push(
          withChildren(block, {
            type: "canvas",
            props: {
              scene: JSON.stringify(block.props?.scene ?? []),
              files: JSON.stringify(block.props?.files ?? {}),
              preview: (block.props?.preview as string) ?? "",
              caption: (block.props?.caption as string) ?? "",
              ...heightProp(block.props?.height),
            },
          }),
        );
        index += 1;
        break;
      }
      case "embed": {
        const url = (block.props?.url as string) ?? "";
        document.push(
          withChildren(block, {
            type: "embed",
            props: {
              url,
              // Khối tạo từ `POST /embeds` mang tiêu đề trong `content`; trùng địa chỉ thì bỏ.
              title: (block.props?.title as string) || (block.content !== url ? block.content : ""),
              ...heightProp(block.props?.height),
            },
          }),
        );
        index += 1;
        break;
      }
      case "callout": {
        document.push(
          withChildren(block, {
            type: "callout",
            props: { level: (block.props?.level as string) ?? "note" },
            content: inline(block.content.split("\n").join(" ")),
          }),
        );
        index += 1;
        break;
      }
      case "image": {
        const attachment = (block.props?.attachment as string) ?? "";
        document.push(
          withChildren(block, {
            type: "image",
            props: {
              url: attachment ? `/api/attachments/${attachment}` : "",
              caption: (block.props?.alt as string) ?? "",
            },
          }),
        );
        index += 1;
        break;
      }
      case "divider": {
        document.push(withChildren(block, { type: "divider" }));
        index += 1;
        break;
      }
      case "table": {
        // Các khối `table` liền nhau là các hàng của **một** bảng; bảng mang id của hàng đầu.
        const tableId = String(roots[index].id);
        const rows: Array<{ cells: string[] }> = [];
        let headerRows = 0;
        while (index < roots.length && roots[index].type === "table") {
          const raw = roots[index].content.trim();
          index += 1;
          const inner = raw.replace(/^\|/, "").replace(/\|$/, "").trim();
          if (SEPARATOR_ROW.test(inner)) {
            // Hàng gạch không phải dữ liệu: nó chỉ nói "mọi hàng phía trên là tiêu đề".
            headerRows = rows.length;
            continue;
          }
          rows.push({ cells: cellsOf(raw) });
        }
        if (rows.length) {
          document.push({
            id: tableId,
            type: "table",
            content: {
              type: "tableContent",
              headerRows,
              rows: rows.map((row) => ({
                cells: row.cells.map((cell) => ({
                  type: "tableCell",
                  content: inline(cell),
                  props: {},
                })),
              })),
            } as unknown as TableContent,
          });
        }
        break;
      }
      default: {
        document.push(
          withChildren(block, { type: "paragraph", content: inline(block.content) }),
        );
        index += 1;
      }
    }
  }

  return document;
}

/**
 * Chuỗi khối của máy chủ → tài liệu BlockNote.
 *
 * Trang rỗng vẫn phải ra một đoạn văn trống: BlockNote không nhận tài liệu không có khối nào.
 */
/**
 * Khối của trình soạn thảo chứa khối máy chủ `id`. Một bảng là nhiều khối máy chủ (mỗi hàng một khối)
 * nhưng chỉ một khối ở trình soạn thảo, mang mã của hàng đầu; nên một hàng bảng phải quy về hàng đầu
 * của cả dãy hàng liền nhau — nếu không, cuộn tới và nháy sáng một đoạn nằm trong bảng sẽ trượt.
 */
export function editorBlockId(blocks: ServerBlock[], id: number): number {
  const roots = blocks.filter((b) => b.parent_block_id === null).sort((a, b) => a.position - b.position || a.id - b.id);
  let at = roots.findIndex((b) => b.id === id);
  if (at < 0 || roots[at].type !== "table") return id;
  while (at > 0 && roots[at - 1].type === "table") at -= 1;
  return roots[at].id;
}

export function blocksToDoc(blocks: ServerBlock[]): EditorBlock[] {
  const document = convert(blocks);
  return document.length ? document : [{ type: "paragraph", content: [] }];
}
