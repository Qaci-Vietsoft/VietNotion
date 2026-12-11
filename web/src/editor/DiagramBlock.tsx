import { createReactBlockSpec } from "@blocknote/react";
import { useEffect, useId, useRef, useState } from "react";

import { api } from "../api";
import { currentDiagramPage } from "./diagramRuntime";
import { renderMermaid } from "./mermaidRenderer";

/**
 * Khối sơ đồ viết bằng chữ.
 *
 * Nguyên văn sơ đồ là nội dung khối và luôn hiện ra để sửa được; hình dựng nằm ngay dưới. Hai
 * bộ dựng hình đi hai đường khác hẳn nhau:
 *
 * * **Mermaid** nạp ngay trên máy người dùng (`import("mermaid")` nên thành một gói riêng,
 *   chỉ tải khi trang thật sự có sơ đồ). Nội dung sơ đồ **không** rời máy để đi dựng hình.
 * * **PlantUML** cần Java nên máy chủ dựng ở một tiến trình riêng có hạn thời gian. Quản trị
 *   viên tắt được, khi đó khối cũ chỉ còn hiện nguyên văn chữ.
 *
 * Sai cú pháp không làm hỏng trang: lỗi được bắt ngay trong khối này và hiện tại chỗ, các
 * khối khác không biết gì.
 */

export const DIAGRAM_ENGINES = {
  mermaid: { label: "Mermaid", runs: "client" },
  plantuml: { label: "PlantUML", runs: "server" },
} as const;

export type DiagramEngine = keyof typeof DIAGRAM_ENGINES;

/** Chữ thuần của nội dung khối (`content: "plain"` cho một mảng đoạn chữ). */
function sourceOf(content: unknown): string {
  if (typeof content === "string") return content;
  if (Array.isArray(content)) return content.map(sourceOf).join("");
  if (typeof content !== "object" || content === null) return "";
  const item = content as { text?: string; content?: unknown };
  return item.text ?? sourceOf(item.content);
}

function messageOf(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  return typeof reason === "string" ? reason : "Không dựng được sơ đồ";
}

interface Preview {
  svg: string | null;
  error: string | null;
  pending: boolean;
}

const IDLE: Preview = { svg: null, error: null, pending: false };

export const DiagramBlock = createReactBlockSpec(
  {
    type: "diagram",
    content: "plain",
    propSchema: {
      engine: { default: "mermaid", values: ["mermaid", "plantuml"] },
      // Máy chủ đặt cờ này khi quản trị viên đã tắt PlantUML cho cả không gian.
      disabled: { default: false },
    },
  },
  {
    render: ({ block, contentRef }) => {
      const engine = (block.props.engine ?? "mermaid") as DiagramEngine;
      const disabled = Boolean(block.props.disabled);
      const source = sourceOf(block.content);
      const [preview, setPreview] = useState<Preview>(IDLE);
      // Đổi sáng/tối giữa chừng thì dựng lại, nếu không sơ đồ giữ màu của chế độ cũ.
      const [scheme, setScheme] = useState(
        () => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false,
      );
      const host = useRef<HTMLDivElement>(null);
      const reactId = useId();
      // `useId` sinh ra dấu hai chấm, mà đó lại là ký tự đặc biệt của bộ chọn CSS mà Mermaid
      // dùng khi dựng hình.
      const svgId = `vn-diagram-${reactId.replace(/[^a-zA-Z0-9]/g, "")}`;

      useEffect(() => {
        const media = window.matchMedia?.("(prefers-color-scheme: dark)");
        if (!media) return undefined;
        const listen = () => setScheme(media.matches);
        media.addEventListener("change", listen);
        return () => media.removeEventListener("change", listen);
      }, []);

      useEffect(() => {
        let cancelled = false;
        if (!source.trim() || disabled) {
          setPreview(IDLE);
          return undefined;
        }
        setPreview({ svg: null, error: null, pending: true });

        const run = async (): Promise<Preview> => {
          if (engine === "plantuml") {
            const page = currentDiagramPage();
            if (page === null) {
              return { svg: null, error: "Chưa biết trang nào, không dựng được", pending: false };
            }
            const result = await api.renderPlantuml(page, source);
            return {
              svg: result.svg ?? null,
              error: result.error ?? null,
              pending: false,
            };
          }
          return { svg: await renderMermaid(svgId, source), error: null, pending: false };
        };

        run()
          .then((next) => {
            if (!cancelled) setPreview(next);
          })
          .catch((reason) => {
            // Mọi lỗi dừng lại ở đây. Khối này báo lỗi, trang vẫn chạy.
            if (!cancelled) setPreview({ svg: null, error: messageOf(reason), pending: false });
          });

        return () => {
          cancelled = true;
        };
      }, [source, engine, disabled, svgId, scheme]);

      useEffect(() => {
        if (!host.current) return;
        // Mermaid trả về chuỗi SVG đã dựng với `securityLevel: "strict"`, tức là đã lọc sạch
        // script và HTML trong nhãn.
        host.current.innerHTML = preview.svg ?? "";
      }, [preview.svg]);

      const label = DIAGRAM_ENGINES[engine]?.label ?? engine;

      return (
        <figure className="vn-diagram" data-type="diagram" data-engine={engine}>
          <div className="vn-diagram-source">
            <span className="vn-diagram-engine" contentEditable={false} aria-hidden="true">
              {label}
            </span>
            <code className="vn-diagram-text" ref={contentRef} />
          </div>
          {disabled ? (
            <p className="vn-diagram-note" contentEditable={false}>
              Quản trị viên đã tắt khối PlantUML cho không gian này, nên sơ đồ chỉ hiện nguyên
              văn chữ.
            </p>
          ) : null}
          {preview.pending ? (
            <p className="vn-diagram-note" contentEditable={false}>
              Đang dựng sơ đồ…
            </p>
          ) : null}
          {preview.error ? (
            <p className="vn-diagram-error" role="status" contentEditable={false}>
              {preview.error}
            </p>
          ) : null}
          <div
            className="vn-diagram-canvas"
            data-testid="vn-diagram-canvas"
            ref={host}
            contentEditable={false}
          />
        </figure>
      );
    },
  },
);
