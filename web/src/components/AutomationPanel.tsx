import { useCallback, useEffect, useState } from "react";

import { api, type Automation, type AutomationAction, type AutomationTrigger, type DbColumn, type WorkspaceMember } from "../api";
import { describeRule, displayPerson, parseValue } from "./automationText";
import { Panel } from "./Panel";

/**
 * Tự động hóa của bảng (NOT-07.3): "khi … thì …". Luật chạy cùng lúc với việc ghi hàng: đặt giá trị
 * một ô (giao việc, đặt ngày) và/hoặc gửi thông báo. Việc luật tự đặt không kích hoạt luật khác.
 */

type Step = { kind: "set" | "notify_user" | "notify_column"; column: string; value: string; user: string; message: string };
const blank = (): Step => ({ kind: "set", column: "", value: "", user: "", message: "" });

export function AutomationPanel({
  table,
  workspace,
  columns,
  onClose,
}: {
  table: number;
  workspace: number;
  columns: DbColumn[];
  onClose: () => void;
}) {
  const [rules, setRules] = useState<Automation[] | null>(null);
  const [members, setMembers] = useState<WorkspaceMember[]>([]);
  const [limit, setLimit] = useState(20);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [name, setName] = useState("");
  const [when, setWhen] = useState<"created" | "changed">("changed");
  const [watch, setWatch] = useState("");
  const [to, setTo] = useState("");
  const [steps, setSteps] = useState<Step[]>([blank()]);

  const plain = columns.filter((c) => !["relation", "rollup", "formula"].includes(c.kind));
  const texty = columns.filter((c) => c.kind === "text" || c.kind === "select");
  const colOf = (id: string) => columns.find((c) => String(c.id) === id);

  const load = useCallback(
    () =>
      api
        .automations(table)
        .then((r) => {
          setRules(r.automations);
          setLimit(r.limit);
        })
        .catch((e: Error) => setError(e.message)),
    [table],
  );
  useEffect(() => {
    void load();
    api.members(workspace).then(setMembers).catch(() => undefined);
  }, [load, workspace]);

  function build(): { rule: { name: string; trigger: AutomationTrigger; actions: AutomationAction[] } } | { problem: string } {
    let trigger: AutomationTrigger = { type: "row_created" };
    if (when === "changed") {
      const column = colOf(watch);
      if (!column) return { problem: "Chọn cột cần theo dõi." };
      trigger = { type: "cell_changed", column: column.id };
      if (to.trim() !== "") {
        const value = parseValue(column.kind, to);
        if (value === undefined) return { problem: `Giá trị “${to}” không hợp với cột “${column.name}”.` };
        trigger.to = value;
      }
    }
    const actions: AutomationAction[] = [];
    for (const step of steps) {
      if (step.kind === "set") {
        const column = colOf(step.column);
        const value = column ? parseValue(column.kind, step.value) : undefined;
        if (!column || value === undefined) return { problem: "Mỗi bước “đặt ô” cần chọn cột và giá trị hợp kiểu." };
        actions.push({ type: "set_cell", column: column.id, value });
      } else if (step.kind === "notify_user") {
        if (!step.user) return { problem: "Chọn người nhận thông báo." };
        actions.push({ type: "notify", user: Number(step.user), ...(step.message.trim() ? { message: step.message.trim() } : {}) });
      } else {
        if (!step.column) return { problem: "Chọn cột chứa tên người nhận." };
        actions.push({ type: "notify", person_column: Number(step.column), ...(step.message.trim() ? { message: step.message.trim() } : {}) });
      }
    }
    const rule = { name: name.trim(), trigger, actions };
    return { rule: { ...rule, name: rule.name || describeRule(rule, columns, members).slice(0, 100) } };
  }

  async function run(work: () => Promise<unknown>) {
    setBusy(true);
    setError(null);
    try {
      await work();
      await load();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  const setStep = (index: number, change: Partial<Step>) => setSteps((now) => now.map((s, i) => (i === index ? { ...s, ...change } : s)));

  return (
    <Panel title="Tự động hóa" onClose={onClose} wide>
      <p className="vn-hint">
        Khi hàng được tạo hoặc một ô đổi giá trị, bảng tự giao việc và gửi thông báo. Việc luật tự đặt không kích hoạt luật khác. Chỉ chủ bảng lập và sửa luật.
      </p>
      {error ? <p className="vn-error">{error}</p> : null}

      {rules && rules.length === 0 ? <p className="vn-hint">Chưa có luật nào.</p> : null}
      {rules?.map((rule) => (
        <div key={rule.id} className="vn-automation-row" data-enabled={rule.enabled}>
          <label>
            <input
              type="checkbox"
              checked={rule.enabled}
              disabled={busy}
              aria-label={`Bật luật ${rule.name}`}
              onChange={(e) => void run(() => api.updateAutomation(table, rule.id, { enabled: e.target.checked }))}
            />{" "}
            <strong>{rule.name}</strong>
          </label>
          <div className="vn-hint">{describeRule(rule, columns, members)}</div>
          <div className="vn-hint">
            Đã chạy {rule.run_count} lần
            {rule.last_run_at ? ` · lần cuối ${new Date(rule.last_run_at).toLocaleString("vi-VN")}` : ""}
          </div>
          {rule.last_error ? <div className="vn-error">Lần chạy gần nhất có bước bị bỏ qua: {rule.last_error}</div> : null}
          <button
            type="button"
            disabled={busy}
            aria-label={`Xoá luật ${rule.name}`}
            onClick={() => {
              if (window.confirm("Xoá luật này?")) void run(() => api.deleteAutomation(table, rule.id));
            }}
          >
            Xoá
          </button>
        </div>
      ))}

      <form
        className="vn-automation-form"
        aria-label="Thêm luật"
        onSubmit={(event) => {
          event.preventDefault();
          const built = build();
          if ("problem" in built) return setError(built.problem);
          void run(async () => {
            await api.createAutomation(table, built.rule);
            setName("");
            setTo("");
            setSteps([blank()]);
          });
        }}
      >
        <h3>Thêm luật</h3>
        <input aria-label="Tên luật" placeholder="Tên luật (không bắt buộc)" value={name} onChange={(e) => setName(e.target.value)} />
        <div>
          <strong>Khi</strong>{" "}
          <select aria-label="Khi nào" value={when} onChange={(e) => setWhen(e.target.value as "created" | "changed")}>
            <option value="changed">một ô đổi giá trị</option>
            <option value="created">có hàng mới</option>
          </select>
          {when === "changed" ? (
            <>
              {" "}
              <select aria-label="Cột theo dõi" value={watch} onChange={(e) => setWatch(e.target.value)}>
                <option value="">Chọn cột…</option>
                {plain.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>{" "}
              thành{" "}
              <input aria-label="Giá trị mới" placeholder="(bất kỳ)" value={to} onChange={(e) => setTo(e.target.value)} size={12} />
            </>
          ) : null}
        </div>
        <div>
          <strong>Thì</strong>
          {steps.map((step, index) => (
            <div key={index} className="vn-automation-step">
              <select aria-label={`Hành động ${index + 1}`} value={step.kind} onChange={(e) => setStep(index, { kind: e.target.value as Step["kind"] })}>
                <option value="set">đặt giá trị một ô (giao việc, đặt ngày…)</option>
                <option value="notify_user">báo cho một người</option>
                <option value="notify_column">báo cho người có tên trong một cột</option>
              </select>
              {step.kind === "set" ? (
                <>
                  <select aria-label={`Cột đặt ${index + 1}`} value={step.column} onChange={(e) => setStep(index, { column: e.target.value })}>
                    <option value="">Cột…</option>
                    {plain.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>
                  {colOf(step.column)?.kind === "text" || colOf(step.column)?.kind === "select" ? (
                    <select aria-label={`Chọn người ${index + 1}`} value="" onChange={(e) => e.target.value && setStep(index, { value: e.target.value })}>
                      <option value="">Điền tên người…</option>
                      {members.map((m) => (
                        <option key={m.id} value={displayPerson(m.subject)}>
                          {displayPerson(m.subject)}
                        </option>
                      ))}
                    </select>
                  ) : null}
                  {colOf(step.column)?.kind === "date" ? (
                    <button type="button" onClick={() => setStep(index, { value: "{today}" })}>
                      Hôm nay
                    </button>
                  ) : null}
                  <input aria-label={`Giá trị đặt ${index + 1}`} placeholder="giá trị" value={step.value} onChange={(e) => setStep(index, { value: e.target.value })} size={14} />
                </>
              ) : null}
              {step.kind === "notify_user" ? (
                <select aria-label={`Người nhận ${index + 1}`} value={step.user} onChange={(e) => setStep(index, { user: e.target.value })}>
                  <option value="">Người nhận…</option>
                  {members.map((m) => (
                    <option key={m.id} value={m.id}>
                      {displayPerson(m.subject)}
                    </option>
                  ))}
                </select>
              ) : null}
              {step.kind === "notify_column" ? (
                <select aria-label={`Cột người nhận ${index + 1}`} value={step.column} onChange={(e) => setStep(index, { column: e.target.value })}>
                  <option value="">Cột chứa tên…</option>
                  {texty.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              ) : null}
              {step.kind !== "set" ? (
                <input
                  aria-label={`Lời nhắn ${index + 1}`}
                  placeholder="Lời nhắn, ví dụ: Việc “{tiêu đề}” đã xong"
                  value={step.message}
                  onChange={(e) => setStep(index, { message: e.target.value })}
                  size={32}
                />
              ) : null}
              {steps.length > 1 ? (
                <button type="button" aria-label={`Bỏ hành động ${index + 1}`} onClick={() => setSteps((now) => now.filter((_, i) => i !== index))}>
                  ✕
                </button>
              ) : null}
            </div>
          ))}
          {steps.length < 5 ? (
            <button type="button" onClick={() => setSteps((now) => [...now, blank()])}>
              ＋ Thêm hành động
            </button>
          ) : null}
        </div>
        <button type="submit" disabled={busy || (rules?.length ?? 0) >= limit}>
          Thêm luật
        </button>
      </form>
    </Panel>
  );
}
