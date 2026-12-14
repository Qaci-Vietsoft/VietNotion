import { useState } from "react";

import type { DbColumn, DbRow, DbView, DbViewRows } from "../api";
import { cellText } from "./DbComputed";
import { byDay, dayNumber, dayString, monthGrid, shiftMonth, timelineLayout } from "./dbViews";

/** Lịch, thư viện và dòng thời gian của bảng dữ liệu (NOT-07.1, đợt Beta). */

const WEEKDAYS = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
const show = cellText;
const title = (row: DbRow) => row.title || "Không tên";

/** Chọn cột ngày cho lịch / dòng thời gian; hiện khi chưa có hoặc cột cũ đã bị xoá. */
function DatePicker({
  label,
  value,
  columns,
  canEdit,
  allowNone,
  onPick,
}: {
  label: string;
  value: number | null;
  columns: DbColumn[];
  canEdit: boolean;
  allowNone?: boolean;
  onPick: (column: number | null) => void;
}) {
  const dates = columns.filter((column) => column.kind === "date");
  return (
    <label className="vn-db-datepick">
      {label}{" "}
      <select
        value={value ?? ""}
        disabled={!canEdit}
        onChange={(event) => onPick(event.target.value === "" ? null : Number(event.target.value))}
      >
        {value === null || allowNone ? <option value="">{allowNone ? "Không có" : "Chọn cột ngày…"}</option> : null}
        {dates.map((column) => (
          <option key={column.id} value={column.id}>
            {column.name}
          </option>
        ))}
      </select>
    </label>
  );
}

function NeedsDate({ kind }: { kind: string }) {
  return (
    <p className="vn-hint">
      {kind} cần một cột Ngày. Thêm cột kiểu Ngày vào bảng, rồi chọn nó ở ô phía trên.
    </p>
  );
}

export function CalendarView({
  view,
  data,
  columns,
  canEdit,
  onOpen,
  onPickDate,
  onAdd,
}: {
  view: DbView;
  data: DbViewRows | null;
  columns: DbColumn[];
  canEdit: boolean;
  onOpen: (page: number) => void;
  onPickDate: (column: number | null) => void;
  onAdd: (day: string) => void;
}) {
  const today = new Date();
  const [cursor, setCursor] = useState({ year: today.getFullYear(), month: today.getMonth() + 1 });
  const picker = <DatePicker label="Theo cột" value={view.date_column ?? null} columns={columns} canEdit={canEdit} onPick={onPickDate} />;
  if (view.date_column == null) {
    return (
      <div className="vn-calendar">
        {picker}
        {columns.some((column) => column.kind === "date") ? null : <NeedsDate kind="Lịch" />}
      </div>
    );
  }
  const rows = data?.rows ?? [];
  const days = byDay(rows, view.date_column);
  const undated = rows.filter((row) => dayNumber(row.cells[String(view.date_column)]) === null);
  const todayKey = dayString(dayNumber(today.toISOString().slice(0, 10))!);
  const move = (by: number) => setCursor((now) => shiftMonth(now.year, now.month, by));

  return (
    <div className="vn-calendar" aria-label={`Lịch tháng ${cursor.month}/${cursor.year}`}>
      <div className="vn-calendar-bar">
        {picker}
        <span className="vn-spacer" />
        <button type="button" aria-label="Tháng trước" onClick={() => move(-1)}>
          ◀
        </button>
        <strong>
          Tháng {cursor.month}/{cursor.year}
        </strong>
        <button type="button" aria-label="Tháng sau" onClick={() => move(1)}>
          ▶
        </button>
        <button type="button" onClick={() => setCursor({ year: today.getFullYear(), month: today.getMonth() + 1 })}>
          Hôm nay
        </button>
      </div>
      <div className="vn-calendar-grid" role="grid">
        {WEEKDAYS.map((name) => (
          <div key={name} className="vn-calendar-head" role="columnheader">
            {name}
          </div>
        ))}
        {monthGrid(cursor.year, cursor.month).flat().map((day) => {
          const inMonth = Number(day.slice(5, 7)) === cursor.month;
          return (
            <div
              key={day}
              role="gridcell"
              className="vn-calendar-day"
              data-outside={!inMonth}
              data-today={day === todayKey}
              data-day={day}
            >
              <span className="vn-calendar-num">{Number(day.slice(8))}</span>
              {(days.get(day) ?? []).map((row) => (
                <button key={row.id} type="button" className="vn-calendar-chip" onClick={() => onOpen(row.id)}>
                  {title(row)}
                </button>
              ))}
              {canEdit && inMonth ? (
                <button type="button" className="vn-calendar-add" aria-label={`Thêm hàng ngày ${day}`} onClick={() => onAdd(day)}>
                  ＋
                </button>
              ) : null}
            </div>
          );
        })}
      </div>
      {undated.length ? (
        <p className="vn-calendar-undated">
          Chưa có ngày:{" "}
          {undated.map((row) => (
            <button key={row.id} type="button" className="vn-calendar-chip" onClick={() => onOpen(row.id)}>
              {title(row)}
            </button>
          ))}
        </p>
      ) : null}
    </div>
  );
}

export function GalleryView({
  data,
  columns,
  canEdit,
  onOpen,
  onAdd,
}: {
  data: DbViewRows | null;
  columns: DbColumn[];
  canEdit: boolean;
  onOpen: (page: number) => void;
  onAdd: () => void;
}) {
  const rows = data?.rows ?? [];
  return (
    <div className="vn-gallery" aria-label="Thư viện thẻ">
      {rows.map((row) => {
        const facts = columns
          .map((column) => ({ column, value: row.cells[String(column.id)] }))
          .filter(({ value }) => value !== undefined && value !== null && value !== "")
          .slice(0, 3);
        return (
          <article key={row.id} className="vn-gallery-card">
            <button type="button" className="vn-gallery-title" onClick={() => onOpen(row.id)}>
              {title(row)}
            </button>
            {facts.map(({ column, value }) => (
              <p key={column.id}>
                <span className="vn-db-mark">{column.name}:</span>{" "}
                {column.kind === "checkbox" ? (value ? "☑" : "☐") : show(value)}
              </p>
            ))}
          </article>
        );
      })}
      {canEdit ? (
        <button type="button" className="vn-gallery-card vn-gallery-new" onClick={onAdd}>
          ＋ Thẻ mới
        </button>
      ) : null}
    </div>
  );
}

export function TimelineView({
  view,
  data,
  columns,
  canEdit,
  onOpen,
  onPickDate,
  onPickEnd,
}: {
  view: DbView;
  data: DbViewRows | null;
  columns: DbColumn[];
  canEdit: boolean;
  onOpen: (page: number) => void;
  onPickDate: (column: number | null) => void;
  onPickEnd: (column: number | null) => void;
}) {
  const pickers = (
    <div className="vn-calendar-bar">
      <DatePicker label="Bắt đầu" value={view.date_column ?? null} columns={columns} canEdit={canEdit} onPick={onPickDate} />
      <DatePicker label="Kết thúc" value={view.end_column ?? null} columns={columns} canEdit={canEdit} allowNone onPick={onPickEnd} />
    </div>
  );
  if (view.date_column == null) {
    return (
      <div className="vn-timeline">
        {pickers}
        {columns.some((column) => column.kind === "date") ? null : <NeedsDate kind="Dòng thời gian" />}
      </div>
    );
  }
  const layout = timelineLayout(data?.rows ?? [], view.date_column, view.end_column ?? null);
  const length = layout.bars.length ? layout.to - layout.from + 1 : 0;
  return (
    <div className="vn-timeline" aria-label="Dòng thời gian">
      {pickers}
      {layout.bars.length ? (
        <div className="vn-timeline-scroll">
          <div className="vn-timeline-axis" style={{ gridTemplateColumns: `repeat(${length}, 34px)` }}>
            {Array.from({ length }, (_, index) => {
              const day = dayString(layout.from + index);
              return (
                <span key={day} className="vn-timeline-tick" data-first={day.endsWith("-01") || index === 0}>
                  {Number(day.slice(8))}
                  {day.endsWith("-01") || index === 0 ? <small>/{Number(day.slice(5, 7))}</small> : null}
                </span>
              );
            })}
          </div>
          {layout.bars.map((bar) => (
            <div key={bar.row.id} className="vn-timeline-row" style={{ gridTemplateColumns: `repeat(${length}, 34px)` }}>
              <button
                type="button"
                className="vn-timeline-bar"
                style={{ gridColumn: `${bar.offset + 1} / span ${bar.span}` }}
                title={`${title(bar.row)} · ${dayString(layout.from + bar.offset)}${bar.span > 1 ? ` → ${dayString(layout.from + bar.offset + bar.span - 1)}` : ""}`}
                onClick={() => onOpen(bar.row.id)}
              >
                {title(bar.row)}
              </button>
            </div>
          ))}
        </div>
      ) : (
        <p className="vn-hint">Chưa có hàng nào có ngày bắt đầu.</p>
      )}
      {layout.undated.length ? (
        <p className="vn-calendar-undated">
          Chưa có ngày bắt đầu:{" "}
          {layout.undated.map((row) => (
            <button key={row.id} type="button" className="vn-calendar-chip" onClick={() => onOpen(row.id)}>
              {title(row)}
            </button>
          ))}
        </p>
      ) : null}
    </div>
  );
}
