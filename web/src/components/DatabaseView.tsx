import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  api,
  ApiError,
  type DbColumn,
  type DbColumnKind,
  type DbCondition,
  type DbPlace,
  type DbRow,
  type DbTable,
  type DbView,
  type DbViewRows,
  type PageRef,
} from "../api";
import { cellText, ColumnConfigFields, ComputedCell, isComputed, RelationCell, type NewConfig } from "./DbComputed";
import { Avatar, inGroup, ME, personIds, personName, PersonCell, PersonChips, usePeople, withPeopleNames, type People } from "./DbPerson";
import { AutomationPanel } from "./AutomationPanel";
import { CalendarView, GalleryView, TimelineView } from "./DbExtraViews";
import type { LucideIcon } from "lucide-react";
import { ArrowLeftRight, Calendar, CalendarDays, CircleDot, Columns3, FunctionSquare, GalleryHorizontal, GanttChart, Hash, Icon, Sigma, SquareCheck, Table, Type, Users, Zap } from "./icons";

/**
 * Bảng dữ liệu của một trang (NOT-07.1): xem dạng bảng hoặc Kanban, lọc, sắp, nhóm, sửa ô theo
 * kiểu cột.
 *
 * Mọi phép lọc, sắp (theo thứ tự tiếng Việt) và nhóm đều do máy chủ làm trên cấu hình của chế độ
 * xem — giao diện chỉ sửa cấu hình rồi đọc lại hàng, không tự lọc trong trình duyệt. Nhờ vậy cấu
 * hình lưu lại cho mọi người cùng xem và không lệch giữa hai cách tính.
 *
 * Mỗi hàng là một trang con: bấm vào tên hàng để mở trang đó.
 */

const KINDS: Array<{ value: DbColumnKind; label: string; icon: LucideIcon }> = [
  { value: "text", label: "Chữ", icon: Type },
  { value: "number", label: "Số", icon: Hash },
  { value: "select", label: "Lựa chọn", icon: CircleDot },
  { value: "date", label: "Ngày", icon: Calendar },
  { value: "checkbox", label: "Ô đánh dấu", icon: SquareCheck },
  { value: "relation", label: "Quan hệ", icon: ArrowLeftRight },
  { value: "person", label: "Người", icon: Users },
  { value: "rollup", label: "Tổng hợp", icon: Sigma },
  { value: "formula", label: "Công thức", icon: FunctionSquare },
];
/** Kiểu đổi qua lại được; quan hệ, người, tổng hợp và công thức có ý nghĩa riêng nên chỉ chọn lúc thêm cột. */
const PLAIN_KINDS = KINDS.filter((k) => !isComputed(k.value) && k.value !== "relation" && k.value !== "person");

const OPS: Array<{ value: string; label: string; needsValue: boolean }> = [
  { value: "eq", label: "là", needsValue: true },
  { value: "ne", label: "không là", needsValue: true },
  { value: "contains", label: "chứa", needsValue: true },
  { value: "gt", label: ">", needsValue: true },
  { value: "lt", label: "<", needsValue: true },
  { value: "is_empty", label: "trống", needsValue: false },
  { value: "is_not_empty", label: "không trống", needsValue: false },
];

/** Mã lỗi của máy chủ bảng dữ liệu, nói lại bằng tiếng Việt. */
const ERRORS: Record<string, string> = {
  bad_column_name: "Tên cột không hợp lệ.",
  duplicate_column_name: "Đã có cột trùng tên.",
  unknown_column_kind: "Kiểu cột không hợp lệ.",
  kanban_needs_group: "Kanban cần chọn một cột để chia nhóm.",
  view_has_no_group_field: "Chế độ xem này chưa chia nhóm theo cột nào.",
  too_many_sorts: "Chỉ sắp theo tối đa 4 cột.",
  title_too_long: "Tên hàng quá dài.",
  bad_body: "Dữ liệu gửi lên không hợp lệ.",
};

function message(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  return ERRORS[text] ?? text;
}

const VIEW_ICON: Record<string, LucideIcon> = {
  kanban: Columns3,
  calendar: CalendarDays,
  gallery: GalleryHorizontal,
  timeline: GanttChart,
};

const kindIcon = (kind: DbColumnKind) => <Icon as={KINDS.find((k) => k.value === kind)?.icon ?? Type} size={14} />;
const display = cellText;

export function DatabaseView({
  table,
  canEdit,
  onOpen,
  databases = [],
  workspace,
}: {
  table: number;
  /** Không gian chứa bảng: cần để chọn người nhận trong luật tự động. */
  workspace?: number;
  canEdit: boolean;
  onOpen: (page: number) => void;
  /** Các bảng dữ liệu trong không gian (gồm cả bảng này, cho việc con / phụ thuộc), để chọn làm đích của cột quan hệ. */
  databases?: PageRef[];
}) {
  const [schema, setSchema] = useState<DbTable | null>(null);
  const [viewId, setViewId] = useState<number | null>(null);
  const [data, setData] = useState<DbViewRows | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [panel, setPanel] = useState<"filter" | "sort" | "group" | "column" | null>(null);
  const [dragging, setDragging] = useState<number | null>(null);
  /** Hàng vừa xoá, để bấm Hoàn tác (hàng nằm trong thùng rác như mọi trang). */
  const [removed, setRemoved] = useState<DbRow | null>(null);
  const [automating, setAutomating] = useState(false);

  const view = schema?.views.find((item) => item.id === viewId) ?? null;
  // Chế độ xem đang hiện, đọc qua ref: `act` chạy sau khi đổi chế độ xem phải nạp hàng của chế độ
  // xem mới, không phải của lần vẽ đã tạo ra nó (lỗi đã gặp: Kanban mới tạo hiện hàng của Bảng).
  const viewRef = useRef<number | null>(null);
  viewRef.current = viewId;

  const loadSchema = useCallback(async () => {
    const next = await api.database(table);
    setSchema(next);
    setViewId((current) =>
      current !== null && next.views.some((item) => item.id === current) ? current : (next.views[0]?.id ?? null),
    );
    return next;
  }, [table]);

  const loadRows = useCallback(async () => {
    const id = viewRef.current;
    if (id === null) return;
    const result = await api.viewRows(table, id);
    // Hai lần nạp chạy đua: chỉ nhận kết quả của chế độ xem vẫn còn đang hiện.
    if (viewRef.current === id) setData(result);
  }, [table]);

  useEffect(() => {
    loadSchema().catch((reason) => setError(message(reason)));
  }, [loadSchema]);

  useEffect(() => {
    setData(null);
    loadRows().catch((reason) => setError(message(reason)));
  }, [loadRows, viewId]);

  /** Mọi thay đổi: làm, rồi đọc lại cấu hình và hàng từ máy chủ. */
  const act = (work: () => Promise<unknown>) => {
    setError(null);
    work()
      .then(() => loadSchema())
      .then(() => loadRows())
      .catch((reason) => setError(message(reason)));
  };

  const current = data && view && data.view.id === view.id ? data : null;
  const columns: DbColumn[] = current?.visible_columns ?? schema?.columns ?? [];
  const allColumns = schema?.columns ?? [];
  const people = usePeople(workspace, allColumns.some((c) => c.kind === "person"));

  /** Giá trị đã có trong cột, để gợi ý khi gõ ô "Lựa chọn". */
  const choices = useMemo(() => {
    const map = new Map<number, string[]>();
    for (const column of allColumns) {
      if (column.kind !== "select") continue;
      const values = new Set<string>();
      for (const row of current?.rows ?? []) {
        const value = row.cells[String(column.id)];
        if (typeof value === "string" && value) values.add(value);
      }
      map.set(column.id, [...values].sort((a, b) => a.localeCompare(b, "vi")));
    }
    return map;
  }, [allColumns, current]);

  function writeCell(row: DbRow, column: DbColumn, raw: string | boolean) {
    let value: unknown = raw;
    if (column.kind === "number") value = raw === "" ? null : Number(raw);
    if (column.kind !== "checkbox" && raw === "") value = null;
    if (column.kind === "number" && typeof value === "number" && Number.isNaN(value)) {
      setError("Ô này chỉ nhận số.");
      return;
    }
    if (row.cells[String(column.id)] === value) return;
    act(() => api.updateRow(table, row.id, { cells: { [String(column.id)]: value } }));
  }

  function writeRelation(row: DbRow, column: DbColumn, ids: number[]) {
    act(() => api.updateRow(table, row.id, { cells: { [String(column.id)]: ids } }));
  }

  function writePerson(row: DbRow, column: DbColumn, ids: number[]) {
    act(() => api.updateRow(table, row.id, { cells: { [String(column.id)]: ids.length ? ids : null } }));
  }

  function editFormula(column: DbColumn) {
    const current = String((column.config as { expr?: string } | undefined)?.expr ?? "");
    const next = window.prompt(`Công thức của cột “${column.name}”`, current);
    if (next === null || next.trim() === "" || next.trim() === current) return;
    act(() => api.updateColumn(table, column.id, { config: { expr: next.trim() } }));
  }

  function changeKind(column: DbColumn, kind: DbColumnKind) {
    setError(null);
    api
      .updateColumn(table, column.id, { kind })
      .catch((reason) => {
        // Đổi kiểu làm mất giá trị không hợp kiểu mới: máy chủ hỏi lại, người dùng quyết.
        if (reason instanceof ApiError && reason.status === 409) {
          if (!window.confirm(`Đổi cột “${column.name}” sang kiểu mới sẽ xoá các giá trị không hợp. Tiếp tục?`)) return;
          return api.updateColumn(table, column.id, { kind }, true);
        }
        throw reason;
      })
      .then(() => loadSchema())
      .then(() => loadRows())
      .catch((reason) => setError(message(reason)));
  }

  function removeColumn(column: DbColumn) {
    if (!window.confirm(`Xoá cột “${column.name}” và mọi giá trị trong cột?`)) return;
    act(() =>
      api.deleteColumn(table, column.id).catch((reason) => {
        if (reason instanceof ApiError && reason.status === 409) return api.deleteColumn(table, column.id, true);
        throw reason;
      }),
    );
  }

  /** Tên chưa dùng cho cột mới: "Cột mới", "Cột mới 2"… (máy chủ không nhận hai cột trùng tên). */
  function freshName(): string {
    const taken = new Set(allColumns.map((c) => c.name));
    let name = "Cột mới";
    for (let n = 2; taken.has(name); n += 1) name = `Cột mới ${n}`;
    return name;
  }

  function removeRow(row: DbRow) {
    setError(null);
    api
      .trashPage(row.id)
      .then(() => setRemoved(row))
      .then(() => loadRows())
      .catch((reason) => setError(message(reason)));
  }

  if (error && !schema) return <p className="vn-error vn-db">{error}</p>;
  if (!schema || !view) return <p className="vn-hint vn-db">Đang mở bảng dữ liệu…</p>;

  const conditions: DbCondition[] =
    view.filter && "all" in view.filter ? (view.filter.all as DbCondition[]) : view.filter && "column" in view.filter ? [view.filter] : [];
  const setConditions = (next: DbCondition[]) =>
    act(() => api.updateView(table, view.id, { filter: next.length ? { all: next } : null }));
  const groupable = allColumns.filter((c) => c.kind === "select" || c.kind === "checkbox" || c.kind === "text" || c.kind === "person");
  // "Việc của tôi": lối tắt cho bộ lọc "Người là tôi", dùng được ở mọi kiểu xem vì bộ lọc nằm trên chế độ xem.
  const personColumn = allColumns.find((c) => c.kind === "person");
  const isMine = (c: DbCondition) => c.column === personColumn?.id && c.op === "eq" && c.value === ME;
  const mine = conditions.some(isMine);

  return (
    <section className="vn-db" aria-label="Bảng dữ liệu">
      <div className="vn-db-views" role="tablist" aria-label="Chế độ xem">
        {schema.views.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={item.id === view.id}
            onClick={() => setViewId(item.id)}
          >
            <Icon as={VIEW_ICON[item.kind] ?? Table} size={14} /> {item.name}
          </button>
        ))}
        {canEdit ? (
          <>
            <button
              type="button"
              className="vn-db-add-view"
              onClick={() => {
                const group = groupable.find((c) => c.kind === "select") ?? groupable[0];
                if (!group) {
                  setError("Cần một cột Lựa chọn để chia Kanban. Thêm cột trước.");
                  return;
                }
                act(async () => {
                  const created = await api.createView(table, { name: "Kanban", kind: "kanban", group_by: group.id });
                  viewRef.current = created.id;
                  setViewId(created.id);
                });
              }}
            >
              ＋ Kanban
            </button>
            {(
              [
                ["calendar", "Lịch"],
                ["gallery", "Thư viện"],
                ["timeline", "Dòng thời gian"],
              ] as const
            ).map(([kind, name]) => (
              <button
                key={kind}
                type="button"
                className="vn-db-add-view"
                onClick={() => {
                  const dates = allColumns.filter((c) => c.kind === "date");
                  const date = dates[0];
                  const endDate = dates[1];
                  if (kind !== "gallery" && !date) {
                    setError(`${name} cần một cột Ngày. Thêm cột kiểu Ngày trước.`);
                    return;
                  }
                  act(async () => {
                    const created = await api.createView(table, {
                      name,
                      kind,
                      ...(kind === "gallery" ? {} : { date_column: date!.id }),
                      // Dòng thời gian: cột ngày thứ hai (nếu có) làm ngày kết thúc.
                      ...(kind === "timeline" && endDate ? { end_column: endDate.id } : {}),
                    });
                    viewRef.current = created.id;
                    setViewId(created.id);
                  });
                }}
              >
                ＋ {name}
              </button>
            ))}
            <button
              type="button"
              className="vn-db-add-view"
              onClick={() =>
                act(async () => {
                  const created = await api.createView(table, { name: "Bảng", kind: "table" });
                  viewRef.current = created.id;
                  setViewId(created.id);
                })
              }
            >
              ＋ Bảng
            </button>
          </>
        ) : null}
        <span className="vn-spacer" />
        {canEdit && workspace !== undefined ? (
          <button type="button" onClick={() => setAutomating(true)}>
            <Icon as={Zap} size={14} /> Tự động hóa
          </button>
        ) : null}
        {personColumn ? (
          <button
            type="button"
            aria-pressed={mine}
            title={`Chỉ hiện hàng có “${personColumn.name}” là bạn`}
            onClick={() =>
              setConditions(mine ? conditions.filter((c) => !isMine(c)) : [...conditions, { column: personColumn.id, op: "eq", value: ME }])
            }
          >
            <Icon as={Users} size={14} /> Của tôi
          </button>
        ) : null}
        <button type="button" aria-pressed={panel === "filter"} onClick={() => setPanel(panel === "filter" ? null : "filter")}>
          Lọc{conditions.length ? ` (${conditions.length})` : ""}
        </button>
        <button type="button" aria-pressed={panel === "sort"} onClick={() => setPanel(panel === "sort" ? null : "sort")}>
          Sắp xếp{view.sorts.length ? ` (${view.sorts.length})` : ""}
        </button>
        {view.kind === "table" ? (
          <button type="button" aria-pressed={panel === "group"} onClick={() => setPanel(panel === "group" ? null : "group")}>
            Nhóm{view.group_by ? " (1)" : ""}
          </button>
        ) : null}
        {canEdit ? (
          <button type="button" aria-pressed={panel === "column"} onClick={() => setPanel(panel === "column" ? null : "column")}>
            ＋ Cột
          </button>
        ) : null}
      </div>

      {error ? <p className="vn-error">{error}</p> : null}

      {panel === "filter" ? (
        <FilterPanel columns={allColumns} conditions={conditions} people={people} onChange={setConditions} />
      ) : null}
      {panel === "sort" ? (
        <div className="vn-db-panel" aria-label="Sắp xếp">
          {view.sorts.map((sort, index) => (
            <div key={index} className="vn-db-panel-row">
              <span>{allColumns.find((c) => c.id === sort.column)?.name ?? "?"}</span>
              <button
                type="button"
                onClick={() =>
                  act(() =>
                    api.updateView(table, view.id, {
                      sorts: view.sorts.map((s, i) => (i === index ? { ...s, descending: !s.descending } : s)),
                    }),
                  )
                }
              >
                {sort.descending ? "Giảm dần ↓" : "Tăng dần ↑"}
              </button>
              <button
                type="button"
                aria-label="Bỏ sắp theo cột này"
                onClick={() => act(() => api.updateView(table, view.id, { sorts: view.sorts.filter((_, i) => i !== index) }))}
              >
                ✕
              </button>
            </div>
          ))}
          <select
            aria-label="Thêm cột để sắp xếp"
            value=""
            onChange={(event) =>
              act(() =>
                api.updateView(table, view.id, {
                  sorts: [...view.sorts, { column: Number(event.target.value), descending: false }],
                }),
              )
            }
          >
            <option value="">＋ Sắp theo cột…</option>
            {allColumns
              .filter((c) => !view.sorts.some((s) => s.column === c.id))
              .map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
          </select>
          <span className="vn-hint">Chữ được sắp theo thứ tự tiếng Việt (a, ă, â, đ…).</span>
        </div>
      ) : null}
      {panel === "group" && view.kind === "table" ? (
        <div className="vn-db-panel" aria-label="Nhóm">
          <select
            aria-label="Nhóm theo cột"
            value={view.group_by ?? ""}
            onChange={(event) =>
              act(() =>
                api.updateView(table, view.id, {
                  group_by: event.target.value === "" ? null : Number(event.target.value),
                }),
              )
            }
          >
            <option value="">Không nhóm</option>
            {groupable.map((c) => (
              <option key={c.id} value={c.id}>
                Nhóm theo {c.name}
              </option>
            ))}
          </select>
        </div>
      ) : null}
      {automating && workspace !== undefined ? (
        <AutomationPanel table={table} workspace={workspace} columns={allColumns} onClose={() => setAutomating(false)} />
      ) : null}
      {panel === "column" && canEdit ? (
        <NewColumn
          columns={allColumns}
          databases={databases}
          onAdd={(name, kind, config) => {
            setPanel(null);
            act(() => api.addColumn(table, { name, kind, ...(config && Object.keys(config).length ? { config } : {}) }));
          }}
        />
      ) : null}

      {view.kind === "calendar" ? (
        <CalendarView
          view={view}
          data={withPeopleNames(current, allColumns, people)}
          columns={allColumns}
          canEdit={canEdit}
          onOpen={onOpen}
          onPickDate={(column) => act(() => api.updateView(table, view.id, { date_column: column }))}
          onAdd={(day) =>
            act(() => api.addRow(table, { title: "", ...(view.date_column ? { cells: { [String(view.date_column)]: day } } : {}) }))
          }
        />
      ) : view.kind === "gallery" ? (
        <GalleryView
          data={withPeopleNames(current, allColumns, people)}
          columns={columns}
          canEdit={canEdit}
          onOpen={onOpen}
          onAdd={() => act(() => api.addRow(table, { title: "" }))}
        />
      ) : view.kind === "timeline" ? (
        <TimelineView
          view={view}
          data={withPeopleNames(current, allColumns, people)}
          columns={allColumns}
          canEdit={canEdit}
          onOpen={onOpen}
          onPickDate={(column) => act(() => api.updateView(table, view.id, { date_column: column }))}
          onPickEnd={(column) => act(() => api.updateView(table, view.id, { end_column: column }))}
        />
      ) : view.kind === "kanban" ? (
        <Kanban
          view={view}
          data={current}
          columns={columns}
          groupColumn={allColumns.find((c) => c.id === view.group_by) ?? null}
          people={people}
          canEdit={canEdit}
          dragging={dragging}
          setDragging={setDragging}
          onOpen={onOpen}
          onMove={(row, value) => act(() => api.updateRow(table, row, { view: view.id, group: value }))}
          onAdd={(value) => act(() => api.addRow(table, { title: "", view: view.id, group: value }))}
        />
      ) : (
        <TableGrid
          view={view}
          data={current}
          columns={columns}
          canEdit={canEdit}
          choices={choices}
          people={people}
          groupColumn={allColumns.find((c) => c.id === view.group_by)}
          onOpen={onOpen}
          onWrite={writeCell}
          onRelation={writeRelation}
          onPerson={writePerson}
          onEditFormula={editFormula}
          onRename={(row, title) => act(() => api.updateRow(table, row.id, { title }))}
          onKind={changeKind}
          onRenameColumn={(column, name) => act(() => api.updateColumn(table, column.id, { name }))}
          onHide={(column) => act(() => api.updateView(table, view.id, { hidden_columns: [...view.hidden_columns, column.id] }))}
          onDelete={removeColumn}
          onAdd={() => act(() => api.addRow(table, { title: "" }))}
          onInsertRow={(place) => act(() => api.addRow(table, { title: "", ...place }))}
          onMoveRow={(row, place) => act(() => api.updateRow(table, row.id, place))}
          onDeleteRow={removeRow}
          onInsertColumn={(place) => act(() => api.addColumn(table, { name: freshName(), kind: "text", ...place }))}
          onMoveColumn={(column, place) => act(() => api.updateColumn(table, column.id, place))}
        />
      )}
      {removed ? (
        <p className="vn-banner vn-notice" role="status">
          <span>Đã xoá hàng “{removed.title || "Không tên"}”. Hàng nằm trong Thùng rác, khôi phục được.</span>
          <button
            type="button"
            onClick={() => {
              const row = removed;
              setRemoved(null);
              act(() => api.restorePage(row.id));
            }}
          >
            Hoàn tác
          </button>
        </p>
      ) : null}
      {view.hidden_columns.length ? (
        <button
          type="button"
          className="vn-db-hidden"
          onClick={() => act(() => api.updateView(table, view.id, { hidden_columns: [] }))}
        >
          Hiện lại {view.hidden_columns.length} cột đang ẩn
        </button>
      ) : null}
    </section>
  );
}

/** Chữ của giá trị trong một điều kiện lọc (cột Người: "tôi" hoặc tên người). */
function conditionValue(column: DbColumn | undefined, value: unknown, people: People): string {
  if (column?.kind === "person") return value === ME ? "tôi" : personName(people, Number(value));
  return display(value);
}

const PERSON_OPS = ["eq", "ne", "is_empty", "is_not_empty"];

function FilterPanel({
  columns,
  conditions,
  people,
  onChange,
}: {
  columns: DbColumn[];
  conditions: DbCondition[];
  people: People;
  onChange: (next: DbCondition[]) => void;
}) {
  const [column, setColumn] = useState<number | "">("");
  const [op, setOp] = useState("eq");
  const [value, setValue] = useState("");
  const chosen = columns.find((c) => c.id === column);
  const needsValue = OPS.find((o) => o.value === op)?.needsValue ?? true;
  const ops = chosen?.kind === "person" ? OPS.filter((o) => PERSON_OPS.includes(o.value)) : OPS;

  return (
    <div className="vn-db-panel" aria-label="Lọc">
      {conditions.map((condition, index) => (
        <div key={index} className="vn-db-panel-row">
          <span>
            {columns.find((c) => c.id === condition.column)?.name ?? "?"}{" "}
            {OPS.find((o) => o.value === condition.op)?.label ?? condition.op}{" "}
            {condition.value !== undefined ? <strong>{conditionValue(columns.find((c) => c.id === condition.column), condition.value, people)}</strong> : null}
          </span>
          <button type="button" aria-label="Bỏ điều kiện" onClick={() => onChange(conditions.filter((_, i) => i !== index))}>
            ✕
          </button>
        </div>
      ))}
      <form
        className="vn-db-panel-row"
        onSubmit={(event) => {
          event.preventDefault();
          if (!chosen) return;
          let parsed: unknown = value;
          if (chosen.kind === "number") parsed = Number(value);
          if (chosen.kind === "checkbox") parsed = value === "true";
          if (chosen.kind === "person") parsed = value === "" || value === ME ? ME : Number(value);
          onChange([...conditions, needsValue ? { column: chosen.id, op, value: parsed } : { column: chosen.id, op }]);
          setValue("");
        }}
      >
        <select
          aria-label="Cột để lọc"
          value={column}
          onChange={(e) => {
            const next = e.target.value === "" ? "" : Number(e.target.value);
            setColumn(next);
            // Phép so đang chọn có thể không dùng được với cột mới (cột Người chỉ có "là", "không là", "trống").
            if (columns.find((c) => c.id === next)?.kind === "person" && !PERSON_OPS.includes(op)) setOp("eq");
          }}
        >
          <option value="">Cột…</option>
          {columns.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
        <select aria-label="Phép so" value={op} onChange={(e) => setOp(e.target.value)}>
          {ops.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>
        {needsValue ? (
          chosen?.kind === "person" ? (
            <select aria-label="Giá trị" value={value || ME} onChange={(e) => setValue(e.target.value)}>
              <option value={ME}>tôi</option>
              {people.members
                .filter((m) => m.id !== people.me)
                .map((m) => (
                  <option key={m.id} value={m.id}>
                    {personName(people, m.id)}
                  </option>
                ))}
            </select>
          ) : chosen?.kind === "checkbox" ? (
            <select aria-label="Giá trị" value={value} onChange={(e) => setValue(e.target.value)}>
              <option value="true">đã đánh dấu</option>
              <option value="false">chưa đánh dấu</option>
            </select>
          ) : (
            <input
              aria-label="Giá trị"
              type={chosen?.kind === "number" ? "number" : chosen?.kind === "date" ? "date" : "text"}
              value={value}
              onChange={(e) => setValue(e.target.value)}
            />
          )
        ) : null}
        <button type="submit" disabled={!chosen}>
          Thêm điều kiện
        </button>
      </form>
      {conditions.length > 1 ? <span className="vn-hint">Hàng phải thoả mọi điều kiện.</span> : null}
    </div>
  );
}

function NewColumn({
  columns,
  databases,
  onAdd,
}: {
  columns: DbColumn[];
  databases: PageRef[];
  onAdd: (name: string, kind: DbColumnKind, config: NewConfig) => void;
}) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState<DbColumnKind>("text");
  // `null` = cấu hình của loại cột này còn thiếu; `{}` = loại cột không cần cấu hình.
  const [config, setConfig] = useState<NewConfig>({});
  return (
    <form
      className="vn-db-panel vn-db-panel-row"
      aria-label="Thêm cột"
      onSubmit={(event) => {
        event.preventDefault();
        if (name.trim() && config) onAdd(name.trim(), kind, config);
      }}
    >
      <input aria-label="Tên cột" placeholder="Tên cột" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
      <select aria-label="Kiểu cột" value={kind} onChange={(e) => setKind(e.target.value as DbColumnKind)}>
        {KINDS.map((k) => (
          <option key={k.value} value={k.value}>
            {k.label}
          </option>
        ))}
      </select>
      <ColumnConfigFields kind={kind} columns={columns} databases={databases} onConfig={setConfig} />
      <button type="submit" disabled={!name.trim() || !config}>
        Thêm cột
      </button>
    </form>
  );
}

function Cell({
  row,
  column,
  canEdit,
  choices,
  onWrite,
  onRelation,
  onPerson,
  people,
  onOpen,
}: {
  row: DbRow;
  column: DbColumn;
  canEdit: boolean;
  choices: string[];
  people: People;
  onWrite: (row: DbRow, column: DbColumn, raw: string | boolean) => void;
  onRelation: (row: DbRow, column: DbColumn, ids: number[]) => void;
  onPerson: (row: DbRow, column: DbColumn, ids: number[]) => void;
  onOpen: (page: number) => void;
}) {
  const value = row.cells[String(column.id)];
  const label = `${column.name} của ${row.title || "hàng không tên"}`;
  if (column.kind === "rollup" || column.kind === "formula") return <ComputedCell value={value} />;
  if (column.kind === "relation") {
    return (
      <RelationCell column={column} value={value} canEdit={canEdit} onOpen={onOpen} onChange={(ids) => onRelation(row, column, ids)} />
    );
  }
  if (column.kind === "person") {
    return <PersonCell column={column} value={value} people={people} canEdit={canEdit} onChange={(ids) => onPerson(row, column, ids)} />;
  }
  if (column.kind === "checkbox") {
    return (
      <input
        type="checkbox"
        aria-label={label}
        checked={value === true}
        disabled={!canEdit}
        onChange={(e) => onWrite(row, column, e.target.checked)}
      />
    );
  }
  if (!canEdit) {
    return column.kind === "select" && value ? <span className="vn-tag">{display(value)}</span> : <span>{display(value)}</span>;
  }
  const listId = `vn-choices-${column.id}`;
  return (
    <>
      <input
        key={display(value)}
        className="vn-db-input"
        aria-label={label}
        type={column.kind === "number" ? "number" : column.kind === "date" ? "date" : "text"}
        defaultValue={display(value)}
        list={column.kind === "select" ? listId : undefined}
        onBlur={(e) => onWrite(row, column, e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing) (e.target as HTMLInputElement).blur();
        }}
      />
      {column.kind === "select" ? (
        <datalist id={listId}>
          {choices.map((choice) => (
            <option key={choice} value={choice} />
          ))}
        </datalist>
      ) : null}
    </>
  );
}

function TableGrid({
  view,
  data,
  columns,
  canEdit,
  choices,
  people,
  groupColumn: groupColumnRow,
  onOpen,
  onWrite,
  onRelation,
  onPerson,
  onEditFormula,
  onRename,
  onKind,
  onRenameColumn,
  onHide,
  onDelete,
  onAdd,
  onInsertRow,
  onMoveRow,
  onDeleteRow,
  onInsertColumn,
  onMoveColumn,
}: {
  view: DbView;
  data: DbViewRows | null;
  columns: DbColumn[];
  canEdit: boolean;
  choices: Map<number, string[]>;
  people: People;
  groupColumn: DbColumn | undefined;
  onPerson: (row: DbRow, column: DbColumn, ids: number[]) => void;
  onInsertRow: (place: DbPlace) => void;
  onMoveRow: (row: DbRow, place: DbPlace) => void;
  onDeleteRow: (row: DbRow) => void;
  onInsertColumn: (place: DbPlace) => void;
  onMoveColumn: (column: DbColumn, place: DbPlace) => void;
  onOpen: (page: number) => void;
  onWrite: (row: DbRow, column: DbColumn, raw: string | boolean) => void;
  onRelation: (row: DbRow, column: DbColumn, ids: number[]) => void;
  onEditFormula: (column: DbColumn) => void;
  onRename: (row: DbRow, title: string) => void;
  onKind: (column: DbColumn, kind: DbColumnKind) => void;
  onRenameColumn: (column: DbColumn, name: string) => void;
  onHide: (column: DbColumn) => void;
  onDelete: (column: DbColumn) => void;
  onAdd: () => void;
}) {
  const [menu, setMenu] = useState<number | null>(null);
  const [rowMenu, setRowMenu] = useState<number | null>(null);
  const [dropAt, setDropAt] = useState<{ row: number; below: boolean } | null>(null);
  const rows = data?.rows ?? [];
  // Đang sắp theo cột thì thứ tự do cột quyết; dời tay không có tác dụng nên không cho.
  const sorted = view.sorts.length > 0;
  const sortedHint = "Đang sắp xếp theo cột — bỏ sắp xếp để tự đổi thứ tự hàng.";
  const groupColumn = view.group_by;
  const sections: Array<{ key: string; label: string | null; rows: DbRow[] }> =
    groupColumn === null
      ? [{ key: "all", label: null, rows }]
      : (data?.groups ?? []).map((group) => ({
          key: display(group.value),
          label:
            group.value === null ? "(Trống)" : groupColumnRow?.kind === "person" ? personName(people, Number(group.value)) : display(group.value),
          rows: rows.filter((row) => inGroup(groupColumnRow, row.cells[String(groupColumn)], group.value, display)),
        }));

  return (
    <div className="vn-db-scroll">
      <table className="vn-db-table">
        <thead>
          <tr>
            <th scope="col">Tên</th>
            {columns.map((column, index) => (
              <th key={column.id} scope="col">
                <button
                  type="button"
                  className="vn-db-head"
                  aria-haspopup="menu"
                  aria-expanded={menu === column.id}
                  disabled={!canEdit}
                  onClick={() => setMenu(menu === column.id ? null : column.id)}
                >
                  <span className="vn-db-kind">{kindIcon(column.kind)}</span> {column.name}
                </button>
                {menu === column.id ? (
                  <div className="vn-menu vn-db-colmenu" role="menu">
                    <input
                      aria-label="Đổi tên cột"
                      defaultValue={column.name}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                          setMenu(null);
                          onRenameColumn(column, (e.target as HTMLInputElement).value.trim());
                        }
                      }}
                    />
                    {isComputed(column.kind) || column.kind === "relation" || column.kind === "person" ? (
                      <span className="vn-hint">
                        {KINDS.find((k) => k.value === column.kind)?.label}
                        {column.kind === "formula" ? ` · ${String((column.config as { expr?: string })?.expr ?? "")}` : ""}
                      </span>
                    ) : (
                      <select
                        aria-label="Đổi kiểu cột"
                        value={column.kind}
                        onChange={(e) => {
                          setMenu(null);
                          onKind(column, e.target.value as DbColumnKind);
                        }}
                      >
                        {PLAIN_KINDS.map((k) => (
                          <option key={k.value} value={k.value}>
                            {k.label}
                          </option>
                        ))}
                      </select>
                    )}
                    {column.kind === "formula" ? (
                      <button type="button" role="menuitem" onClick={() => { setMenu(null); onEditFormula(column); }}>
                        ƒ Sửa công thức
                      </button>
                    ) : null}
                    <button type="button" role="menuitem" onClick={() => { setMenu(null); onInsertColumn({ before: column.id }); }}>
                      ← Thêm cột bên trái
                    </button>
                    <button type="button" role="menuitem" onClick={() => { setMenu(null); onInsertColumn({ after: column.id }); }}>
                      Thêm cột bên phải →
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      disabled={index === 0}
                      onClick={() => { setMenu(null); onMoveColumn(column, { before: columns[index - 1].id }); }}
                    >
                      ← Chuyển sang trái
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      disabled={index === columns.length - 1}
                      onClick={() => { setMenu(null); onMoveColumn(column, { after: columns[index + 1].id }); }}
                    >
                      Chuyển sang phải →
                    </button>
                    <button type="button" role="menuitem" onClick={() => { setMenu(null); onHide(column); }}>
                      Ẩn cột trong chế độ xem này
                    </button>
                    <button type="button" role="menuitem" onClick={() => { setMenu(null); onDelete(column); }}>
                      Xoá cột
                    </button>
                  </div>
                ) : null}
              </th>
            ))}
          </tr>
        </thead>
        {sections.map((section) => (
          <tbody key={section.key}>
            {section.label !== null ? (
              <tr className="vn-db-group">
                <th colSpan={columns.length + 1} scope="rowgroup">
                  <span className="vn-tag">{section.label}</span> <span className="vn-hint">{section.rows.length}</span>
                </th>
              </tr>
            ) : null}
            {section.rows.map((row, index) => (
              <tr
                key={row.id}
                className={dropAt?.row === row.id ? (dropAt.below ? "is-drop-below" : "is-drop-above") : undefined}
                onDragOver={(event) => {
                  if (!canEdit || sorted || !event.dataTransfer.types.includes("text/vn-dbrow")) return;
                  event.preventDefault();
                  const box = event.currentTarget.getBoundingClientRect();
                  setDropAt({ row: row.id, below: event.clientY > box.top + box.height / 2 });
                }}
                onDragLeave={() => setDropAt(null)}
                onDrop={(event) => {
                  const moving = Number(event.dataTransfer.getData("text/vn-dbrow"));
                  const below = dropAt?.below ?? false;
                  setDropAt(null);
                  if (!moving || moving === row.id || sorted) return;
                  event.preventDefault();
                  const dragged = rows.find((item) => item.id === moving);
                  if (dragged) onMoveRow(dragged, below ? { after: row.id } : { before: row.id });
                }}
              >
                <td className="vn-db-title">
                  {canEdit ? (
                    <span className="vn-db-rowtools">
                      <button
                        type="button"
                        className="vn-db-handle"
                        aria-label={`Thao tác với hàng ${row.title || "không tên"}`}
                        aria-haspopup="menu"
                        aria-expanded={rowMenu === row.id}
                        title={sorted ? sortedHint : "Kéo để đổi chỗ, bấm để mở thao tác"}
                        draggable={!sorted}
                        onDragStart={(event) => {
                          event.dataTransfer.setData("text/vn-dbrow", String(row.id));
                          event.dataTransfer.effectAllowed = "move";
                        }}
                        onClick={() => setRowMenu(rowMenu === row.id ? null : row.id)}
                      >
                        ⋮⋮
                      </button>
                      {rowMenu === row.id ? (
                        <div className="vn-menu vn-db-rowmenu" role="menu">
                          <button type="button" role="menuitem" onClick={() => { setRowMenu(null); onInsertRow({ before: row.id }); }}>
                            ↑ Thêm hàng phía trên
                          </button>
                          <button type="button" role="menuitem" onClick={() => { setRowMenu(null); onInsertRow({ after: row.id }); }}>
                            ↓ Thêm hàng phía dưới
                          </button>
                          <button
                            type="button"
                            role="menuitem"
                            disabled={sorted || index === 0}
                            title={sorted ? sortedHint : undefined}
                            onClick={() => { setRowMenu(null); onMoveRow(row, { before: section.rows[index - 1].id }); }}
                          >
                            Chuyển lên
                          </button>
                          <button
                            type="button"
                            role="menuitem"
                            disabled={sorted || index === section.rows.length - 1}
                            title={sorted ? sortedHint : undefined}
                            onClick={() => { setRowMenu(null); onMoveRow(row, { after: section.rows[index + 1].id }); }}
                          >
                            Chuyển xuống
                          </button>
                          <button type="button" role="menuitem" className="is-danger" onClick={() => { setRowMenu(null); onDeleteRow(row); }}>
                            Xoá hàng
                          </button>
                        </div>
                      ) : null}
                    </span>
                  ) : null}
                  {canEdit ? (
                    <input
                      key={row.title}
                      className="vn-db-input"
                      aria-label="Tên hàng"
                      placeholder="Không tên"
                      defaultValue={row.title}
                      onBlur={(e) => e.target.value !== row.title && onRename(row, e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && !e.nativeEvent.isComposing) (e.target as HTMLInputElement).blur();
                      }}
                    />
                  ) : (
                    <span>{row.title || "Không tên"}</span>
                  )}
                  <button type="button" className="vn-db-open" aria-label={`Mở trang ${row.title || "không tên"}`} onClick={() => onOpen(row.id)}>
                    Mở ↗
                  </button>
                </td>
                {columns.map((column) => (
                  <td key={column.id}>
                    <Cell
                      row={row}
                      column={column}
                      canEdit={canEdit}
                      choices={choices.get(column.id) ?? []}
                      onWrite={onWrite}
                      people={people}
                      onRelation={onRelation}
                      onPerson={onPerson}
                      onOpen={onOpen}
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        ))}
      </table>
      {rows.length === 0 ? <p className="vn-hint vn-db-empty">Chưa có hàng nào khớp chế độ xem này.</p> : null}
      {canEdit ? (
        <button type="button" className="vn-db-addrow" onClick={onAdd}>
          ＋ Hàng mới
        </button>
      ) : null}
      {data ? <p className="vn-hint vn-db-count">{data.count} hàng</p> : null}
    </div>
  );
}

function Kanban({
  view,
  data,
  columns,
  groupColumn,
  people,
  canEdit,
  dragging,
  setDragging,
  onOpen,
  onMove,
  onAdd,
}: {
  view: DbView;
  data: DbViewRows | null;
  columns: DbColumn[];
  groupColumn: DbColumn | null;
  people: People;
  canEdit: boolean;
  dragging: number | null;
  setDragging: (row: number | null) => void;
  onOpen: (page: number) => void;
  onMove: (row: number, value: unknown) => void;
  onAdd: (value: unknown) => void;
}) {
  // Máy chủ chỉ trả nhóm đang có hàng: kéo thẻ cuối ra khỏi "Xong" thì cột "Xong" biến mất và
  // không kéo về được. Nhớ mọi giá trị đã thấy trong phiên, cộng các cột người dùng vừa thêm.
  const seen = useRef(new Map<number, unknown[]>());
  const [fresh, setFresh] = useState("");
  if (!groupColumn) return <p className="vn-hint">Kanban “{view.name}” chưa chọn cột để chia nhóm.</p>;
  const rows = data?.rows ?? [];
  const known = seen.current.get(groupColumn.id) ?? [];
  for (const group of data?.groups ?? []) {
    if (!known.some((value) => display(value) === display(group.value))) known.push(group.value);
  }
  seen.current.set(groupColumn.id, known);
  // Cột trống ("Trống") luôn đứng đầu, như Notion; còn lại theo thứ tự xuất hiện.
  const values: unknown[] = [...known.filter((v) => v === null), ...known.filter((v) => v !== null)];
  const key = String(groupColumn.id);
  const others = columns.filter((column) => column.id !== groupColumn.id);
  const byPerson = groupColumn.kind === "person";
  const valueLabel = (value: unknown) => (value === null ? "Trống" : byPerson ? personName(people, Number(value)) : display(value));

  return (
    <div className="vn-kanban" aria-label={`Kanban theo ${groupColumn.name}`}>
      {values.map((value) => {
        const cards = rows.filter((row) => inGroup(groupColumn, row.cells[key], value, display));
        return (
          <section
            key={display(value) || "∅"}
            className="vn-kanban-col"
            aria-label={`Cột ${valueLabel(value)}`}
            onDragOver={(event) => canEdit && event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault();
              // Mã hàng đi theo `dataTransfer` (chuẩn kéo thả), state chỉ là phương án dự phòng:
              // `drop` có thể tới trước khi React kịp cập nhật state của `dragstart`.
              const carried = Number(event.dataTransfer?.getData("text/vn-row"));
              const row = carried || dragging;
              if (row) onMove(row, value);
              setDragging(null);
            }}
          >
            <header>
              <span className="vn-tag">
                {byPerson && value !== null ? <Avatar name={valueLabel(value)} /> : null} {valueLabel(value)}
              </span>
              <span className="vn-hint">{cards.length}</span>
            </header>
            {cards.map((row) => (
              <article
                key={row.id}
                className="vn-kanban-card"
                draggable={canEdit}
                onDragStart={(event) => {
                  // Firefox không bắt đầu kéo nếu không có `setData`.
                  event.dataTransfer?.setData("text/vn-row", String(row.id));
                  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
                  setDragging(row.id);
                }}
                onDragEnd={() => setDragging(null)}
              >
                <button type="button" className="vn-kanban-title" onClick={() => onOpen(row.id)}>
                  {row.title || "Không tên"}
                </button>
                {others.map((column) => {
                  const cell = row.cells[String(column.id)];
                  if (cell === undefined || cell === null || cell === "") return null;
                  return (
                    <span key={column.id} className="vn-hint">
                      {column.name}:{" "}
                      {column.kind === "checkbox" ? (
                        cell ? "☑" : "☐"
                      ) : column.kind === "person" ? (
                        <PersonChips ids={personIds(cell)} people={people} />
                      ) : (
                        display(cell)
                      )}
                    </span>
                  );
                })}
              </article>
            ))}
            {canEdit ? (
              <button type="button" className="vn-kanban-add" onClick={() => onAdd(value)}>
                ＋ Thẻ mới
              </button>
            ) : null}
          </section>
        );
      })}
      {canEdit && byPerson ? (
        <select
          className="vn-kanban-col vn-kanban-new"
          aria-label={`Thêm cột ${groupColumn.name} mới`}
          value=""
          onChange={(e) => {
            if (!e.target.value) return;
            known.push(Number(e.target.value));
            setFresh(e.target.value);
          }}
        >
          <option value="">＋ Người…</option>
          {people.members
            .filter((m) => !known.some((value) => value === m.id))
            .map((m) => (
              <option key={m.id} value={m.id}>
                {personName(people, m.id)}
              </option>
            ))}
        </select>
      ) : null}
      {canEdit && groupColumn.kind !== "checkbox" && !byPerson ? (
        <form
          className="vn-kanban-col vn-kanban-new"
          onSubmit={(event) => {
            event.preventDefault();
            const value = fresh.trim();
            if (!value) return;
            known.push(value);
            setFresh("");
            onAdd(value);
          }}
        >
          <input
            aria-label={`Thêm cột ${groupColumn.name} mới`}
            placeholder={`＋ ${groupColumn.name} mới`}
            value={fresh}
            onChange={(e) => setFresh(e.target.value)}
          />
        </form>
      ) : null}
    </div>
  );
}
