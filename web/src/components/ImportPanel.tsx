import { useEffect, useRef, useState } from "react";

import { api, type ImportJob, type ImportFormat, type ColumnKind } from "../api";
import { Panel } from "./Panel";

/**
 * Nhập tệp vào làm trang con: Notion (.zip), Word (.docx), Markdown (.md), CSV (.csv).
 *
 * CSV đi qua một bước xem trước vì kiểu cột là thứ đoán sai thì mất dữ liệu: một cột số điện
 * thoại bị đoán thành số sẽ mất số 0 ở đầu. Nên người dùng sửa kiểu cột **trước** khi nhập,
 * và hủy ở bước này thì không hàng nào được tạo.
 *
 * Các định dạng còn lại chạy ở tiến trình nền, nên màn hình này hỏi tiến độ theo nhịp cho tới
 * khi xong — đóng trình duyệt giữa chừng cũng không làm hỏng việc nhập.
 */

const FORMATS: Array<{ value: ImportFormat; label: string; accept: string }> = [
  { value: "notion", label: "Notion (.zip)", accept: ".zip" },
  { value: "word", label: "Word (.docx)", accept: ".docx" },
  { value: "markdown", label: "Markdown (.md)", accept: ".md,.markdown" },
  { value: "csv", label: "CSV (.csv)", accept: ".csv" },
];

const KINDS: Array<{ value: ColumnKind; label: string }> = [
  { value: "text", label: "Chữ" },
  { value: "number", label: "Số" },
  { value: "date", label: "Ngày" },
];

/** Đoán định dạng từ đuôi tệp; người dùng vẫn đổi lại được. */
function formatOf(name: string): ImportFormat {
  const lower = name.toLowerCase();
  if (lower.endsWith(".zip")) return "notion";
  if (lower.endsWith(".docx")) return "word";
  if (lower.endsWith(".csv")) return "csv";
  return "markdown";
}

/** Trạng thái việc nhập, nói bằng lời thường. */
const STATUS: Record<ImportJob["status"], string> = {
  pending_preview: "Chờ bạn kiểm lại",
  running: "Đang nhập…",
  done: "Xong",
  failed: "Không nhập được",
  cancelled: "Đã hủy",
};

export function ImportPanel({
  page,
  prepare,
  hostTitle,
  onClose,
  onFinished,
}: {
  /** Trang nhận tệp (tệp thành trang con của nó). Không có thì dùng `prepare`. */
  page?: number;
  /** Nhập từ Trang chủ/thanh bên: tạo (hoặc tìm) trang chứa ngay trước khi gửi tệp. */
  prepare?: () => Promise<number>;
  /** Tên trang chứa khi nhập từ ngoài, để nói cho người dùng tệp sẽ nằm ở đâu. */
  hostTitle?: string;
  onClose: () => void;
  /** `host` là trang đã nhận tệp, để mở ra cho người dùng xem. */
  onFinished: (message: string, host: number) => void;
}) {
  const [host, setHost] = useState<number | null>(page ?? null);
  const [file, setFile] = useState<File | null>(null);
  const [format, setFormat] = useState<ImportFormat>("markdown");
  const [job, setJob] = useState<ImportJob | null>(null);
  const [kinds, setKinds] = useState<ColumnKind[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const polling = useRef<number | undefined>(undefined);

  // Hỏi tiến độ cho tới khi việc nhập dừng hẳn.
  useEffect(() => {
    if (!job || job.status !== "running") return undefined;
    polling.current = window.setInterval(() => {
      api
        .importStatus(job.id)
        .then((next) => {
          setJob(next);
          if (next.status === "done" && host !== null) {
            onFinished(`Đã nhập xong ${next.done_items}/${next.total_items} mục từ tệp.`, host);
          }
        })
        .catch((reason: Error) => setError(reason.message));
    }, 700);
    return () => window.clearInterval(polling.current);
  }, [job, onFinished, host]);

  const send = () => {
    if (!file) return;
    setBusy(true);
    setError(null);
    const target = host !== null ? Promise.resolve(host) : prepare ? prepare() : Promise.reject(new Error("Chưa chọn trang nhận tệp"));
    target
      .then((id) => {
        setHost(id);
        return api.startImport(id, format, file);
      })
      .then((started) => {
        setJob(started);
        const columns = started.preview?.columns ?? [];
        setKinds(columns.map((column) => column.kind));
      })
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  };

  const confirm = () => {
    if (!job) return;
    setBusy(true);
    api
      .confirmImport(job.id, kinds)
      .then(() => host !== null && onFinished("Đã nhập xong tệp CSV.", host))
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  };

  const cancel = () => {
    if (!job) {
      onClose();
      return;
    }
    api
      .cancelImport(job.id)
      .then(() => onClose())
      .catch((reason: Error) => setError(reason.message));
  };

  const preview = job?.status === "pending_preview" ? job.preview : null;
  const skipped = (job?.report?.skipped ?? []) as string[];

  return (
    <Panel
      title={page !== undefined ? "Nhập tệp vào trang này" : "Nhập tệp"}
      onClose={onClose}
      wide={Boolean(preview)}
      footer={
        preview ? (
          <>
            <button type="button" onClick={cancel}>
              Hủy, không tạo gì
            </button>
            <button type="button" onClick={confirm} disabled={busy}>
              {busy ? "Đang nhập…" : "Nhập với kiểu cột này"}
            </button>
          </>
        ) : job ? null : (
          <button type="button" onClick={send} disabled={!file || busy}>
            {busy ? "Đang đọc tệp…" : "Nhập"}
          </button>
        )
      }
    >
      {error ? <p className="vn-error">{error}</p> : null}

      {!job ? (
        <>
          <p className="vn-hint">
            {page !== undefined
              ? "Tệp được nhập thành trang con của trang đang mở."
              : `Mang ghi chú cũ vào VietNotion: bài viết Word, tệp Markdown, bản xuất từ Notion hoặc bảng CSV. Tệp sẽ nằm trong trang “${hostTitle ?? "Tệp đã nhập"}” ở mục Của tôi.`}{" "}
            Phần không chuyển được sẽ liệt kê lại sau khi xong.
          </p>
          <label className="vn-field">
            <span>Tệp</span>
            <input
              type="file"
              accept={FORMATS.map((item) => item.accept).join(",")}
              onChange={(event) => {
                const picked = event.target.files?.[0] ?? null;
                setFile(picked);
                if (picked) setFormat(formatOf(picked.name));
              }}
            />
          </label>
          <label className="vn-field">
            <span>Định dạng</span>
            <select
              value={format}
              onChange={(event) => setFormat(event.target.value as ImportFormat)}
            >
              {FORMATS.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
          </label>
        </>
      ) : null}

      {preview ? (
        <>
          <p className="vn-hint">
            Đã đọc {preview.rows} hàng. Kiểm lại kiểu cột trước khi nhập: cột để kiểu{" "}
            <strong>Số</strong> sẽ mất số 0 ở đầu, nên số điện thoại và mã số nên để{" "}
            <strong>Chữ</strong>.
          </p>
          <table className="vn-preview">
            <thead>
              <tr>
                {preview.columns.map((column, index) => (
                  <th key={column.name}>
                    <span>{column.name}</span>
                    <select
                      aria-label={`Kiểu cột ${column.name}`}
                      value={kinds[index] ?? column.kind}
                      onChange={(event) => {
                        const next = [...kinds];
                        next[index] = event.target.value as ColumnKind;
                        setKinds(next);
                      }}
                    >
                      {KINDS.map((kind) => (
                        <option key={kind.value} value={kind.value}>
                          {kind.label}
                        </option>
                      ))}
                    </select>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {preview.sample.map((row, index) => (
                <tr key={index}>
                  {preview.columns.map((column, cell) => (
                    <td key={column.name}>{row[cell] ?? ""}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </>
      ) : null}

      {job && !preview ? (
        <>
          <p>
            Trạng thái: <strong>{STATUS[job.status] ?? job.status}</strong> — {job.done_items ?? 0}/{job.total_items ?? "?"} mục.
          </p>
          {job.error ? <p className="vn-error">{job.error}</p> : null}
          {skipped.length ? (
            <>
              <h3>Phần không chuyển được</h3>
              <ul className="vn-hint">
                {skipped.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </>
          ) : null}
        </>
      ) : null}
    </Panel>
  );
}
