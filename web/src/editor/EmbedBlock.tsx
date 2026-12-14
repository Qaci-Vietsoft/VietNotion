import { createReactBlockSpec } from "@blocknote/react";
import { FrameResizeGrip } from "./FrameResize";
import { useState } from "react";

/**
 * Khối nhúng nội dung ngoài (NOT-04.1): dán một địa chỉ, khối hiện thẻ liên kết; với nguồn
 * trong danh sách cho phép (YouTube, Figma, Google Docs…) có nút **Tải nội dung nhúng**.
 *
 * Hai điều cố ý:
 *
 * * **Không có yêu cầu mạng nào trước khi bấm.** Mở trang không tải khung nhúng, không tải
 *   ảnh xem trước: trang nội bộ không báo cho bên thứ ba biết ai đang đọc gì. Bấm mới tải, và
 *   không nhớ lần bấm — mở lại trang thì lại là thẻ tĩnh.
 * * **Không tin thuộc tính đã lưu.** Có khung tương tác hay không, `sandbox` là gì, đều tính
 *   lại từ địa chỉ theo cùng danh sách với máy chủ (`INTERACTIVE_HOSTS` trong
 *   `crates/server/src/pages/embeds.rs`). Máy chủ cũng tự tính lại lúc lưu.
 */

/** Phải trùng `INTERACTIVE_HOSTS` của máy chủ. */
export const INTERACTIVE_HOSTS = [
  "youtube.com",
  "youtube-nocookie.com",
  "youtu.be",
  "vimeo.com",
  "docs.google.com",
  "drive.google.com",
  "figma.com",
  "codesandbox.io",
  "codepen.io",
  "spotify.com",
  "soundcloud.com",
];

/** Phải trùng `SANDBOX` của máy chủ: không có `allow-same-origin`. */
export const SANDBOX = "allow-scripts allow-popups allow-presentation";

export function parseWebUrl(raw: string): URL | null {
  try {
    const url = new URL(raw.trim());
    return url.protocol === "http:" || url.protocol === "https:" ? url : null;
  } catch {
    return null;
  }
}

export function isInteractive(url: URL): boolean {
  const host = url.hostname.replace(/\.$/, "").toLowerCase();
  return INTERACTIVE_HOSTS.some((allowed) => host === allowed || host.endsWith(`.${allowed}`));
}

/** Địa chỉ dùng trong khung: trang xem của YouTube/Vimeo/Docs không cho nhúng nguyên dạng. */
export function frameSource(url: URL): string {
  const host = url.hostname.toLowerCase().replace(/^www\./, "");
  if (host === "youtu.be") return `https://www.youtube-nocookie.com/embed/${url.pathname.slice(1)}`;
  if (host.endsWith("youtube.com")) {
    const id = url.searchParams.get("v") ?? url.pathname.match(/\/(?:embed|shorts)\/([^/]+)/)?.[1];
    if (id) return `https://www.youtube-nocookie.com/embed/${encodeURIComponent(id)}`;
  }
  if (host === "vimeo.com") {
    const id = url.pathname.match(/^\/(\d+)/)?.[1];
    if (id) return `https://player.vimeo.com/video/${id}`;
  }
  if (host.endsWith("figma.com")) {
    return `https://www.figma.com/embed?embed_host=vietnotion&url=${encodeURIComponent(url.href)}`;
  }
  if (host === "docs.google.com" || host === "drive.google.com") {
    return url.href.replace(/\/(edit|view)(\?.*)?(#.*)?$/, "/preview");
  }
  return url.href;
}

export const EmbedBlock = createReactBlockSpec(
  {
    type: "embed",
    content: "none",
    propSchema: {
      url: { default: "" },
      title: { default: "" },
      /** Chiều cao khung tải nội dung; người dùng kéo tay nắm để đổi. */
      height: { default: 360 },
    },
  },
  {
    render: ({ block, editor }) => {
      const [draft, setDraft] = useState("");
      const [liveHeight, setLiveHeight] = useState<number | null>(null);
      const [wrong, setWrong] = useState(false);
      const [loaded, setLoaded] = useState(false);
      const url = parseWebUrl(block.props.url);

      if (!url) {
        if (!editor.isEditable) return <div className="vn-embed is-empty">Khối nhúng chưa có địa chỉ.</div>;
        const submit = () => {
          const parsed = parseWebUrl(draft);
          if (!parsed) {
            setWrong(true);
            return;
          }
          editor.updateBlock(block, { props: { url: parsed.href, title: "" } });
        };
        return (
          <div className="vn-embed is-empty" contentEditable={false}>
            <input
              aria-label="Địa chỉ cần nhúng"
              placeholder="Dán địa chỉ (YouTube, Figma, Google Docs, trang web…) rồi Enter"
              value={draft}
              onChange={(event) => {
                setDraft(event.target.value);
                setWrong(false);
              }}
              onKeyDown={(event) => {
                event.stopPropagation();
                if (event.key === "Enter") {
                  event.preventDefault();
                  submit();
                }
              }}
            />
            <button type="button" onClick={submit}>
              Nhúng
            </button>
            {wrong ? <span className="vn-error">Cần một địa chỉ bắt đầu bằng http:// hoặc https://</span> : null}
          </div>
        );
      }

      const interactive = isInteractive(url);
      const label = block.props.title || url.hostname.replace(/^www\./, "") + url.pathname.replace(/\/$/, "");
      return (
        <div className="vn-embed" data-type="embed" contentEditable={false}>
          <div className="vn-embed-card">
            <span className="vn-embed-icon" aria-hidden="true">
              {interactive ? "▶" : "🔗"}
            </span>
            <span className="vn-embed-text">
              <strong>{label}</strong>
              <a href={url.href} target="_blank" rel="noopener noreferrer" referrerPolicy="no-referrer">
                {url.href}
              </a>
            </span>
            {interactive && !loaded ? (
              <button type="button" onClick={() => setLoaded(true)}>
                Tải nội dung nhúng
              </button>
            ) : null}
            {loaded ? (
              <button type="button" onClick={() => setLoaded(false)}>
                Đóng
              </button>
            ) : null}
          </div>
          {interactive && loaded ? (
            <iframe
              className="vn-embed-frame"
              style={{ height: liveHeight ?? (Number(block.props.height) || 360) }}
              title={label}
              src={frameSource(url)}
              sandbox={SANDBOX}
              referrerPolicy="no-referrer"
              allow="fullscreen; picture-in-picture"
            />
          ) : null}
          {interactive && loaded && editor.isEditable ? (
            <FrameResizeGrip
              height={liveHeight ?? (Number(block.props.height) || 360)}
              fallback={360}
              onLive={setLiveHeight}
              onCommit={(next) => {
                setLiveHeight(null);
                editor.updateBlock(block, { props: { height: next } });
              }}
            />
          ) : null}
          {!interactive ? (
            <p className="vn-hint">Nguồn này không nằm trong danh sách được nhúng khung; chỉ hiện liên kết.</p>
          ) : null}
        </div>
      );
    },
  },
);
