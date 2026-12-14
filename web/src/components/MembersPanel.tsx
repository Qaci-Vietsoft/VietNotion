import { useEffect, useState } from "react";

import { api, ApiError, type WorkspaceMember, type WorkspaceRole } from "../api";
import { Panel } from "./Panel";

/**
 * Thành viên của một không gian: ai đang ở trong, và (với quản trị) thêm hay mời ra.
 *
 * Chia sẻ trang chỉ cấp được cho người đã là thành viên, nên thiếu màn này thì không có cách
 * nào đưa người mới vào làm việc chung. Quyền do máy chủ quyết: thành viên thường chỉ xem danh
 * sách; quản trị không tự mời mình ra được (máy chủ chặn), nên không bày nút đó.
 */

function displayName(subject: string): string {
  return subject.startsWith("dev:") ? subject.slice(4) : subject;
}

const ROLE_LABEL: Record<WorkspaceRole, string> = { admin: "Quản trị", member: "Thành viên" };

function reason(error: unknown, name: string): string {
  if (error instanceof ApiError) {
    if (error.status === 404) return `Chưa có tài khoản nào tên “${name}”. Người đó cần đăng nhập VietNotion một lần trước.`;
    if (error.status === 400) return `“${name}” đã là thành viên không gian này.`;
    if (error.status === 403) return "Chỉ quản trị không gian mới thêm hoặc mời người ra được.";
  }
  return error instanceof Error ? error.message : String(error);
}

export function MembersPanel({
  workspace,
  workspaceName,
  isAdmin,
  me,
  onClose,
}: {
  workspace: number;
  workspaceName: string;
  isAdmin: boolean;
  me: number | null;
  onClose: () => void;
}) {
  const [members, setMembers] = useState<WorkspaceMember[] | null>(null);
  const [name, setName] = useState("");
  const [role, setRole] = useState<WorkspaceRole>("member");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () =>
    api
      .members(workspace)
      .then(setMembers)
      .catch((failure: Error) => setError(failure.message));

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace]);

  function add() {
    const wanted = name.trim();
    if (!wanted) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    api
      .addMember(workspace, wanted, role)
      .then((added) => {
        setName("");
        setNotice(`Đã thêm ${displayName(added.subject)} vào “${workspaceName}”.`);
        return load();
      })
      .catch((failure: unknown) => setError(reason(failure, wanted)))
      .finally(() => setBusy(false));
  }

  function remove(member: WorkspaceMember) {
    const who = displayName(member.subject);
    if (!window.confirm(`Mời ${who} ra khỏi “${workspaceName}”? Mọi quyền riêng của họ trên các trang ở đây cũng bị thu.`)) return;
    setBusy(true);
    setError(null);
    api
      .removeMember(workspace, member.id)
      .then(() => {
        setNotice(`Đã mời ${who} ra khỏi không gian.`);
        return load();
      })
      .catch((failure: unknown) => setError(reason(failure, who)))
      .finally(() => setBusy(false));
  }

  return (
    <Panel title="Thành viên không gian" onClose={onClose} wide>
      {error ? <p className="vn-error">{error}</p> : null}
      {notice ? <p className="vn-hint">{notice}</p> : null}
      <section>
        <h3>{workspaceName}</h3>
        {members === null ? (
          <p className="vn-hint">Đang đọc danh sách…</p>
        ) : (
          <ul className="vn-share-list">
            {members.map((member) => (
              <li key={member.id}>
                <span>
                  {displayName(member.subject)}
                  {member.id === me ? " (bạn)" : ""}
                </span>
                <span className="vn-hint">{ROLE_LABEL[member.role] ?? member.role}</span>
                {isAdmin && member.id !== me ? (
                  <button type="button" disabled={busy} onClick={() => remove(member)}>
                    Mời ra
                  </button>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </section>

      {isAdmin ? (
        <section>
          <h3>Thêm người</h3>
          <form
            className="vn-share-add"
            onSubmit={(event) => {
              event.preventDefault();
              add();
            }}
          >
            <input
              aria-label="Tên người cần thêm"
              placeholder="Tên đăng nhập, ví dụ: Bình"
              value={name}
              disabled={busy}
              onChange={(event) => setName(event.target.value)}
            />
            <select
              aria-label="Vai trò trong không gian"
              value={role}
              disabled={busy}
              onChange={(event) => setRole(event.target.value as WorkspaceRole)}
            >
              <option value="member">Thành viên</option>
              <option value="admin">Quản trị</option>
            </select>
            <button type="submit" disabled={busy || !name.trim()}>
              Thêm
            </button>
          </form>
          <p className="vn-hint">
            Thành viên mới chưa xem được trang nào cho tới khi được chia sẻ (nút Chia sẻ trên từng trang).
          </p>
        </section>
      ) : (
        <p className="vn-hint">Chỉ quản trị không gian mới thêm được người.</p>
      )}
    </Panel>
  );
}
