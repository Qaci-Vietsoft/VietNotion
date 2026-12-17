import { useEffect, useState } from "react";

import { api, type DbColumn, type DbRow, type DbViewRows, type WorkspaceMember } from "../api";
import { displayPerson } from "./automationText";

/** Cột Người (người phụ trách) của bảng dữ liệu: chọn thành viên, avatar chữ cái đầu, lọc "là tôi". */

/** Giá trị của bộ lọc cột Người: người đang xem. Máy chủ đổi thành mã người dùng lúc đọc. */
export const ME = "me";

export interface People {
  members: WorkspaceMember[];
  /** Mã người đang xem; `null` khi chưa biết. */
  me: number | null;
}

export const NO_PEOPLE: People = { members: [], me: null };

export function personName(people: People, id: number): string {
  const member = people.members.find((m) => m.id === id);
  return member ? displayPerson(member.subject) : `Người ${id}`;
}

/** Mã người trong một ô Người (ô trống hoặc sai kiểu → rỗng). */
export function personIds(value: unknown): number[] {
  return Array.isArray(value) ? value.filter((id): id is number => typeof id === "number") : [];
}

/** Hàng thuộc nhóm `value` của cột xếp nhóm? Cột Người: có mặt trong mảng; cột khác: so chữ. */
export function inGroup(column: DbColumn | undefined, cell: unknown, value: unknown, text: (v: unknown) => string): boolean {
  if (column?.kind === "person") {
    const ids = personIds(cell);
    return value === null ? ids.length === 0 : ids.includes(Number(value));
  }
  return text(cell ?? null) === text(value);
}

/** Nạp danh sách thành viên và mã người xem, chỉ khi bảng có cột Người. */
export function usePeople(workspace: number | undefined, needed: boolean): People {
  const [people, setPeople] = useState<People>(NO_PEOPLE);
  useEffect(() => {
    if (!needed || workspace === undefined) return;
    let cancelled = false;
    Promise.all([api.members(workspace), api.me().then((u) => u.id).catch(() => null)])
      .then(([members, me]) => !cancelled && setPeople({ members, me }))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [workspace, needed]);
  return people;
}

/** Cho các chế độ xem chỉ đọc chữ (lịch, thư viện, dòng thời gian): ô Người → tên người. */
export function withPeopleNames(data: DbViewRows | null, columns: DbColumn[], people: People): DbViewRows | null {
  const personColumns = columns.filter((c) => c.kind === "person").map((c) => String(c.id));
  if (!data || personColumns.length === 0) return data;
  const rows: DbRow[] = data.rows.map((row) => {
    const cells = { ...row.cells };
    for (const key of personColumns) {
      if (cells[key] !== undefined) cells[key] = personIds(cells[key]).map((id) => ({ id, title: personName(people, id) }));
    }
    return { ...row, cells };
  });
  return { ...data, rows };
}

export function Avatar({ name }: { name: string }) {
  return (
    <span className="vn-avatar vn-db-avatar" aria-hidden="true">
      {[...name.trim()][0]?.toUpperCase() ?? "?"}
    </span>
  );
}

/** Các người đã chọn, mỗi người một avatar chữ cái đầu kèm tên. */
export function PersonChips({ ids, people }: { ids: number[]; people: People }) {
  return (
    <>
      {ids.map((id) => (
        <span key={id} className="vn-db-person" title={personName(people, id)}>
          <Avatar name={personName(people, id)} /> {personName(people, id)}
        </span>
      ))}
    </>
  );
}

/** Ô Người: avatar những người đã chọn và, khi sửa được, danh sách thành viên để bật/tắt. */
export function PersonCell({
  column,
  value,
  people,
  canEdit,
  onChange,
}: {
  column: DbColumn;
  value: unknown;
  people: People;
  canEdit: boolean;
  onChange: (ids: number[]) => void;
}) {
  const ids = personIds(value);
  /** Toạ độ nút "＋" lúc mở: menu định vị cố định để vùng cuộn của bảng không cắt mất. */
  const [open, setOpen] = useState<{ top: number; left: number } | null>(null);
  return (
    <span className="vn-db-people">
      <PersonChips ids={ids} people={people} />
      {canEdit ? (
        <button
          type="button"
          className="vn-db-chip-add"
          aria-label={`Chọn người cho cột ${column.name}`}
          aria-expanded={open !== null}
          onClick={(event) => {
            const box = event.currentTarget.getBoundingClientRect();
            setOpen(open ? null : { top: box.bottom + 4, left: box.left });
          }}
        >
          ＋
        </button>
      ) : null}
      {open && canEdit ? (
        <div className="vn-menu vn-db-person-menu" style={{ top: open.top, left: open.left }} role="group" aria-label={`Người của cột ${column.name}`}>
          {people.members.length === 0 ? <span className="vn-hint">Chưa có thành viên để chọn.</span> : null}
          {people.members.map((member) => (
            <label key={member.id}>
              <input
                type="checkbox"
                checked={ids.includes(member.id)}
                onChange={(event) => onChange(event.target.checked ? [...ids, member.id] : ids.filter((id) => id !== member.id))}
              />{" "}
              <Avatar name={displayPerson(member.subject)} /> {displayPerson(member.subject)}
            </label>
          ))}
          <button type="button" onClick={() => setOpen(null)}>
            Xong
          </button>
        </div>
      ) : null}
    </span>
  );
}
