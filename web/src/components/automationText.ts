import type { AutomationAction, AutomationInput, AutomationTrigger, DbColumn, DbColumnKind, WorkspaceMember } from "../api";

/** Lời mô tả một luật tự động bằng tiếng Việt, và đổi giá trị người dùng gõ sang đúng kiểu cột. */

const person = (subject: string) => (subject.startsWith("dev:") ? subject.slice(4) : subject);

export function valueText(value: unknown): string {
  if (value === "{today}") return "ngày hôm nay";
  if (typeof value === "boolean") return value ? "có" : "không";
  return String(value ?? "");
}

export function describeTrigger(trigger: AutomationTrigger, columns: DbColumn[]): string {
  if (trigger.type === "row_created") return "Khi có hàng mới";
  const name = columns.find((c) => c.id === trigger.column)?.name ?? "cột đã xoá";
  const to = trigger.to !== undefined ? ` thành “${valueText(trigger.to)}”` : "";
  const from = trigger.from !== undefined ? ` từ “${valueText(trigger.from)}”` : "";
  return `Khi “${name}” đổi${from}${to}`;
}

export function describeAction(action: AutomationAction, columns: DbColumn[], members: WorkspaceMember[]): string {
  const col = (id: number) => columns.find((c) => c.id === id)?.name ?? "cột đã xoá";
  if (action.type === "set_cell") return `đặt “${col(action.column)}” = ${valueText(action.value)}`;
  const who =
    action.user !== undefined
      ? person(members.find((m) => m.id === action.user)?.subject ?? `người ${action.user}`)
      : `người có tên trong “${col(action.person_column ?? 0)}”`;
  return `báo cho ${who}`;
}

export function describeRule(rule: AutomationInput, columns: DbColumn[], members: WorkspaceMember[]): string {
  return `${describeTrigger(rule.trigger, columns)} → ${rule.actions.map((a) => describeAction(a, columns, members)).join("; ")}`;
}

/** Giá trị người dùng gõ → giá trị đúng kiểu cột; `undefined` nếu không hợp (ví dụ chữ ở cột số). */
export function parseValue(kind: DbColumnKind, raw: string): unknown {
  const text = raw.trim();
  if (kind === "number") return text !== "" && Number.isFinite(Number(text)) ? Number(text) : undefined;
  if (kind === "checkbox") return text === "true" ? true : text === "false" ? false : undefined;
  if (kind === "date") return text === "{today}" || /^\d{4}-\d{2}-\d{2}$/.test(text) ? text : undefined;
  return text === "" ? undefined : text;
}

export { person as displayPerson };
