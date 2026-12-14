import { useEffect, useState } from "react";

import {
  api,
  type PageGrant,
  type PagePermissions,
  type PageRole,
  type WorkspaceMember,
} from "../api";
import { Panel } from "./Panel";
import { PublishSection } from "./PublishSection";

/**
 * Màn hình chia sẻ một trang: ai đang có quyền gì, cấp và thu quyền, và chọn giữa thừa
 * hưởng quyền từ trang cha hay đặt quyền riêng cho trang này.
 *
 * Chỉ chủ trang mở được màn hình này — máy chủ từ chối người khác — nên khi nhận lỗi thì
 * hiện nguyên câu từ chối chứ không đoán hộ lý do.
 */

const ROLES: { value: PageRole; label: string; hint: string }[] = [
  { value: "viewer", label: "Xem", hint: "Chỉ đọc nội dung" },
  { value: "commenter", label: "Nhận xét", hint: "Đọc và để lại nhận xét" },
  { value: "editor", label: "Sửa", hint: "Đọc, nhận xét và sửa nội dung" },
  { value: "owner", label: "Quản lý", hint: "Toàn quyền, kể cả chia sẻ cho người khác" },
];

/** Bỏ tiền tố của tầng xác thực để người dùng đọc ra tên quen thuộc. */
function displayName(subject: string): string {
  return subject.startsWith("dev:") ? subject.slice(4) : subject;
}

export function SharePanel({
  page,
  workspace,
  onClose,
  onChanged,
}: {
  page: number;
  workspace: number;
  onClose: () => void;
  onChanged: (message: string) => void;
}) {
  const [permissions, setPermissions] = useState<PagePermissions | null>(null);
  const [members, setMembers] = useState<WorkspaceMember[] | null>(null);
  // Máy chủ cấm tự đổi hay tự thu quyền của chính mình (để chủ trang không tự khoá mình ra
  // ngoài). Biết mình là ai thì không bày ra những nút chắc chắn bị từ chối.
  const [me, setMe] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [adding, setAdding] = useState("");
  const [addingRole, setAddingRole] = useState<PageRole>("viewer");

  function reload(): Promise<void> {
    return Promise.all([api.permissions(page), api.members(workspace)])
      .then(([seen, list]) => {
        setPermissions(seen);
        setMembers(list);
        setError(null);
      })
      .catch((reason: Error) => setError(reason.message));
  }

  useEffect(() => {
    let cancelled = false;
    Promise.all([api.permissions(page), api.members(workspace), api.me()])
      .then(([seen, list, self]) => {
        if (cancelled) return;
        setPermissions(seen);
        setMembers(list);
        setMe(self.id);
      })
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [page, workspace]);

  /** Mọi thao tác đổi quyền đều nạp lại từ máy chủ: quyền là thứ không được đoán. */
  function act(work: Promise<unknown>, message: string): void {
    setBusy(true);
    work
      .then(() => reload())
      .then(() => onChanged(message))
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  }

  const granted = new Set((permissions?.grants ?? []).map((grant) => grant.id));
  const candidates = (members ?? []).filter(
    (member) => !granted.has(member.id) && member.id !== me,
  );

  return (
    <Panel title="Chia sẻ trang" onClose={onClose} wide>
      {error ? <p className="vn-error">{error}</p> : null}

      {permissions === null ? (
        <p className="vn-hint">Đang đọc quyền…</p>
      ) : (
        <>
          <section>
            <h3>Nguồn quyền</h3>
            <p className="vn-hint">
              {permissions.inherit
                ? "Trang này đang thừa hưởng quyền từ trang cha. Đổi quyền ở trang cha thì trang này đổi theo."
                : "Trang này đã đặt quyền riêng. Đổi quyền ở trang cha không còn ảnh hưởng tới nó."}
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                act(
                  api.setInheritance(page, !permissions.inherit),
                  permissions.inherit
                    ? "Đã đặt quyền riêng cho trang. Những người đang có quyền vẫn giữ nguyên quyền."
                    : "Trang đã thừa hưởng lại quyền từ trang cha.",
                )
              }
            >
              {permissions.inherit ? "Đặt quyền riêng cho trang này" : "Thừa hưởng lại từ trang cha"}
            </button>
            {permissions.inherit ? null : (
              <p className="vn-hint">
                Lưu ý: những người đã được cấp quyền riêng ở đây vẫn giữ quyền kể cả khi bật
                thừa hưởng lại. Muốn bỏ thì thu từng người bên dưới.
              </p>
            )}
          </section>

          <section>
            <h3>Người có quyền</h3>
            {permissions.grants.length === 0 ? (
              <p className="vn-hint">Chưa cấp quyền riêng cho ai ở trang này.</p>
            ) : (
              <ul className="vn-share-list">
                {permissions.grants.map((grant: PageGrant) =>
                  grant.id === me ? (
                    <li key={grant.id}>
                      <span>{displayName(grant.subject)} (bạn)</span>
                      <span className="vn-hint">
                        {ROLES.find((role) => role.value === grant.role)?.label ?? grant.role}
                      </span>
                    </li>
                  ) : (
                  <li key={grant.id}>
                    <span>{displayName(grant.subject)}</span>
                    <select
                      aria-label={`Vai trò của ${displayName(grant.subject)}`}
                      value={grant.role}
                      disabled={busy}
                      onChange={(event) =>
                        act(
                          api.grant(page, grant.id, event.target.value as PageRole),
                          `Đã đổi vai trò của ${displayName(grant.subject)}.`,
                        )
                      }
                    >
                      {ROLES.map((role) => (
                        <option key={role.value} value={role.value} title={role.hint}>
                          {role.label}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        act(
                          api.revoke(page, grant.id),
                          `Đã thu quyền của ${displayName(grant.subject)}.`,
                        )
                      }
                    >
                      Thu quyền
                    </button>
                  </li>
                  ),
                )}
              </ul>
            )}
          </section>

          <section>
            <h3>Thêm người</h3>
            {candidates.length === 0 ? (
              <p className="vn-hint">
                Mọi thành viên trong không gian đều đã có quyền riêng ở trang này.
              </p>
            ) : (
              <div className="vn-share-add">
                <select
                  aria-label="Chọn người trong không gian"
                  value={adding}
                  disabled={busy}
                  onChange={(event) => setAdding(event.target.value)}
                >
                  <option value="">— chọn người —</option>
                  {candidates.map((member) => (
                    <option key={member.id} value={String(member.id)}>
                      {displayName(member.subject)}
                    </option>
                  ))}
                </select>
                <select
                  aria-label="Vai trò sẽ cấp"
                  value={addingRole}
                  disabled={busy}
                  onChange={(event) => setAddingRole(event.target.value as PageRole)}
                >
                  {ROLES.map((role) => (
                    <option key={role.value} value={role.value} title={role.hint}>
                      {role.label}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={busy || adding === ""}
                  onClick={() => {
                    const target = Number(adding);
                    const who = candidates.find((member) => member.id === target);
                    setAdding("");
                    act(
                      api.grant(page, target, addingRole),
                      `Đã chia sẻ trang cho ${displayName(who?.subject ?? String(target))}.`,
                    );
                  }}
                >
                  Chia sẻ
                </button>
              </div>
            )}
            <p className="vn-hint">
              Chỉ chia sẻ được cho người đã là thành viên không gian. Người ngoài không gian
              không mở được trang nào, kể cả khi được cấp quyền riêng.
            </p>
          </section>
        </>
      )}
      <PublishSection page={page} onChanged={onChanged} />
    </Panel>
  );
}
