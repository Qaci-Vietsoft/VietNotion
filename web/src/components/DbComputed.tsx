import { useEffect, useState } from "react";

import { api, type DbColumn, type DbColumnKind, type PageRef } from "../api";

/** Cột quan hệ, tổng hợp và công thức của bảng dữ liệu (NOT-07.2). */

export const COMPUTED_KINDS: DbColumnKind[] = ["relation", "rollup", "formula"];
export const isComputed = (kind: DbColumnKind) => COMPUTED_KINDS.includes(kind);

export interface LinkedRow {
  id: number;
  title: string;
}

/** Số hiển thị gọn: 3000 → "3000", 2.5 → "2.5", 1/3 → "0.333333". */
export function formatNumber(value: number): string {
  return Number.isInteger(value) ? String(value) : String(Number(value.toFixed(6)));
}

/** Chữ hiển thị của một ô bất kỳ (kanban, thư viện, lịch): quan hệ → tên hàng, công thức lỗi → #LỖI. */
export function cellText(value: unknown): string {
  if (value === null || value === undefined) return "";
  if (Array.isArray(value)) return value.map((item) => (item && typeof item === "object" ? String((item as LinkedRow).title || "Không tên") : String(item))).join(", ");
  if (typeof value === "object") return "error" in (value as object) ? "#LỖI" : "";
  if (typeof value === "number") return formatNumber(value);
  return String(value);
}

export function ComputedCell({ value }: { value: unknown }) {
  if (value && typeof value === "object" && "error" in value) {
    const reason = String((value as { error: unknown }).error);
    return (
      <span className="vn-db-formula-error" title={reason}>
        #LỖI
      </span>
    );
  }
  if (typeof value === "number") return <span>{formatNumber(value)}</span>;
  if (typeof value === "boolean") return <span>{value ? "☑" : "☐"}</span>;
  return <span>{value === null || value === undefined ? "" : String(value)}</span>;
}

/** Ô quan hệ: các hàng đã liên kết (bấm để mở) và, khi sửa được, chọn thêm hàng từ bảng đích. */
export function RelationCell({
  column,
  value,
  canEdit,
  onOpen,
  onChange,
}: {
  column: DbColumn;
  value: unknown;
  canEdit: boolean;
  onOpen: (page: number) => void;
  onChange: (ids: number[]) => void;
}) {
  const linked: LinkedRow[] = Array.isArray(value) ? (value as LinkedRow[]) : [];
  const [picking, setPicking] = useState(false);
  const [options, setOptions] = useState<LinkedRow[] | null>(null);
  const target = Number((column.config as { target_table?: number } | undefined)?.target_table);

  useEffect(() => {
    if (!picking || options !== null || !target) return;
    let cancelled = false;
    api
      .database(target)
      .then((table) => api.viewRows(target, table.views[0].id))
      .then((result) => !cancelled && setOptions(result.rows.map((row) => ({ id: row.id, title: row.title }))))
      .catch(() => !cancelled && setOptions([]));
    return () => {
      cancelled = true;
    };
  }, [picking, options, target]);

  const ids = linked.map((item) => item.id);
  const available = (options ?? []).filter((option) => !ids.includes(option.id));
  return (
    <span className="vn-db-relation">
      {linked.map((item) => (
        <span key={item.id} className="vn-tag vn-db-chip">
          <button type="button" className="vn-db-chip-open" onClick={() => onOpen(item.id)}>
            {item.title || "Không tên"}
          </button>
          {canEdit ? (
            <button
              type="button"
              aria-label={`Bỏ liên kết ${item.title || "hàng"}`}
              onClick={() => onChange(ids.filter((id) => id !== item.id))}
            >
              ✕
            </button>
          ) : null}
        </span>
      ))}
      {canEdit ? (
        picking ? (
          <select
            aria-label={`Thêm liên kết cho cột ${column.name}`}
            value=""
            autoFocus
            onChange={(event) => {
              setPicking(false);
              if (event.target.value) onChange([...ids, Number(event.target.value)]);
            }}
            onBlur={() => setPicking(false)}
          >
            <option value="">{options === null ? "Đang tải…" : available.length ? "Chọn hàng…" : "Không còn hàng để chọn"}</option>
            {available.map((option) => (
              <option key={option.id} value={option.id}>
                {option.title || "Không tên"}
              </option>
            ))}
          </select>
        ) : (
          <button type="button" className="vn-db-chip-add" aria-label={`Liên kết hàng cho cột ${column.name}`} onClick={() => setPicking(true)}>
            ＋
          </button>
        )
      ) : null}
    </span>
  );
}

export type NewConfig = Record<string, unknown> | null;

const FUNCTIONS: Array<{ value: string; label: string }> = [
  { value: "count", label: "Đếm số hàng" },
  { value: "sum", label: "Tổng" },
  { value: "avg", label: "Trung bình" },
  { value: "min", label: "Nhỏ nhất" },
  { value: "max", label: "Lớn nhất" },
];

/**
 * Phần cấu hình thêm khi tạo cột quan hệ / tổng hợp / công thức. `onConfig` nhận cấu hình đủ để
 * gửi lên máy chủ, hoặc `null` khi còn thiếu (nút Thêm cột tắt).
 */
export function ColumnConfigFields({
  kind,
  columns,
  databases,
  onConfig,
}: {
  kind: DbColumnKind;
  columns: DbColumn[];
  databases: PageRef[];
  onConfig: (config: NewConfig) => void;
}) {
  const [target, setTarget] = useState<number | null>(databases[0]?.id ?? null);
  const [relation, setRelation] = useState<number | null>(null);
  const [fn, setFn] = useState("count");
  const [column, setColumn] = useState<number | null>(null);
  const [expr, setExpr] = useState("");
  const [targetColumns, setTargetColumns] = useState<DbColumn[]>([]);

  const relations = columns.filter((c) => c.kind === "relation");
  const chosenRelation = relations.find((c) => c.id === (relation ?? relations[0]?.id));
  const rollupTable = Number((chosenRelation?.config as { target_table?: number } | undefined)?.target_table) || null;

  useEffect(() => {
    if (kind !== "rollup" || !rollupTable) {
      setTargetColumns([]);
      return;
    }
    let cancelled = false;
    api
      .database(rollupTable)
      .then((table) => !cancelled && setTargetColumns(table.columns))
      .catch(() => !cancelled && setTargetColumns([]));
    return () => {
      cancelled = true;
    };
  }, [kind, rollupTable]);

  const usable = targetColumns.filter((c) => (fn === "min" || fn === "max" ? c.kind === "number" || c.kind === "date" : c.kind === "number"));
  const pickedColumn = usable.find((c) => c.id === column) ?? usable[0];

  useEffect(() => {
    if (kind === "relation") onConfig(target ? { target_table: target } : null);
    else if (kind === "rollup") {
      if (!chosenRelation) onConfig(null);
      else if (fn === "count") onConfig({ relation: chosenRelation.id, fn });
      else onConfig(pickedColumn ? { relation: chosenRelation.id, fn, target: pickedColumn.id } : null);
    } else if (kind === "formula") onConfig(expr.trim() ? { expr: expr.trim() } : null);
    else onConfig({});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [kind, target, chosenRelation?.id, fn, pickedColumn?.id, expr]);

  if (kind === "relation") {
    return databases.length ? (
      <select aria-label="Bảng liên kết tới" value={target ?? ""} onChange={(e) => setTarget(Number(e.target.value))}>
        {databases.map((d) => (
          <option key={d.id} value={d.id}>
            {d.title || "Bảng không tên"}
          </option>
        ))}
      </select>
    ) : (
      <span className="vn-hint">Cần một bảng dữ liệu khác trong không gian để liên kết tới.</span>
    );
  }
  if (kind === "rollup") {
    return relations.length ? (
      <>
        <select aria-label="Qua cột quan hệ" value={chosenRelation?.id ?? ""} onChange={(e) => setRelation(Number(e.target.value))}>
          {relations.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
        <select aria-label="Phép tính" value={fn} onChange={(e) => setFn(e.target.value)}>
          {FUNCTIONS.map((f) => (
            <option key={f.value} value={f.value}>
              {f.label}
            </option>
          ))}
        </select>
        {fn !== "count" ? (
          <select aria-label="Cột cần tính" value={pickedColumn?.id ?? ""} onChange={(e) => setColumn(Number(e.target.value))}>
            {usable.length ? null : <option value="">Bảng đích chưa có cột phù hợp</option>}
            {usable.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        ) : null}
      </>
    ) : (
      <span className="vn-hint">Cần thêm một cột Quan hệ trước.</span>
    );
  }
  if (kind === "formula") {
    return (
      <input
        aria-label="Công thức"
        placeholder={'prop("Số lượng") * prop("Đơn giá")'}
        value={expr}
        onChange={(e) => setExpr(e.target.value)}
        title='Hàm: if round floor ceil abs min max concat length upper lower contains empty days. Lấy giá trị cột bằng prop("Tên cột").'
      />
    );
  }
  return null;
}
