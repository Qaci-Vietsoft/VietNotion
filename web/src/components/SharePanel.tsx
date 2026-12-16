import { useEffect, useMemo, useRef, useState } from "react";

import { api, type Invitation, type PagePermissions, type PageRole, type WorkspaceMember } from "../api";
import { matchesWords } from "../editor/vietnamese";
import { pageLink } from "../links";
import { Building2, Check, Icon, Link2, Lock, Mail, X } from "./icons";
import { Panel } from "./Panel";
import { PublishSection } from "./PublishSection";
import { displayName, PAGE_ROLES as ROLES, pageRoleLabel } from "./roles";

/**
 * Hộp chia sẻ một trang, bố cục quen thuộc của các ứng dụng ghi chú:
 *
 * 1. **Một ô mời duy nhất**: gõ tên thành viên (gợi ý ngay) hoặc email người ngoài, chọn quyền,
 *    bấm Mời. Thành viên được cấp quyền ngay; người ngoài nhận lời mời, chấp nhận xong thì là
 *    khách — chỉ thấy đúng trang này.
 * 2. **Người có quyền**: ai mở được trang mà không chỉ nhờ quyền chung, đổi quyền hay gỡ ngay tại
 *    dòng đó; lời mời đang chờ nằm cùng danh sách.
 * 3. **Quyền chung**: chỉ người được mời, hoặc mọi thành viên không gian với một mức quyền. Trang
 *    con nói rõ đang theo trang cha nào.
 * 4. **Sao chép liên kết** tới trang (`#/p/<id>`): người nhận có quyền thì mở thẳng trang đó.
 *
 * Chỉ chủ trang mở được hộp này — máy chủ từ chối người khác — nên khi nhận lỗi thì hiện nguyên
 * câu từ chối chứ không đoán hộ lý do. Mọi thao tác đổi quyền đều đọc lại từ máy chủ.
 */
export function SharePanel({
  page,
  workspace,
  workspaceName = "",
  title = "",
  onClose,
  onChanged,
}: {
  page: number;
  workspace: number;
  workspaceName?: string;
  title?: string;
  onClose: () => void;
  onChanged: (message: string) => void;
}) {
  const [permissions, setPermissions] = useState<PagePermissions | null>(null);
  const [members, setMembers] = useState<WorkspaceMember[]>([]);
  // Máy chủ cấm tự đổi hay tự thu quyền của chính mình (để chủ trang không tự khoá mình ra
  // ngoài). Biết mình là ai thì không bày ra những nút chắc chắn bị từ chối.
  const [me, setMe] = useState<number | null>(null);
  const [pending, setPending] = useState<Invitation[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  function reload(): Promise<void> {
    return Promise.all([api.permissions(page), api.members(workspace), api.pageInvitations(page)])
      .then(([seen, list, waiting]) => {
        setPermissions(seen);
        setMembers(list);
        setPending(waiting);
        setError(null);
      })
      .catch((reason: Error) => setError(reason.message));
  }

  useEffect(() => {
    let cancelled = false;
    Promise.all([api.permissions(page), api.members(workspace), api.me(), api.pageInvitations(page)])
      .then(([seen, list, self, waiting]) => {
        if (cancelled) return;
        setPermissions(seen);
        setMembers(list);
        setMe(self.id);
        setPending(waiting);
      })
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [page, workspace]);

  /** Mọi thao tác đổi quyền đều nạp lại từ máy chủ: quyền thừa hưởng theo cây, không đoán được. */
  function act(work: Promise<unknown>, message: string): Promise<void> {
    setBusy(true);
    return work
      .then(() => reload())
      .then(() => onChanged(message))
      .catch((reason: unknown) => setError(reason instanceof Error ? reason.message : String(reason)))
      .finally(() => setBusy(false));
  }

  // Bản máy chủ cũ chưa trả `people`: dùng danh sách cấp riêng.
  const people = permissions?.people ?? (permissions?.grants ?? []).map((grant) => ({ ...grant, guest: false, explicit: true }));
  const listed = new Set(people.map((person) => person.id));

  function copyLink() {
    const link = pageLink(page);
    const done = () => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    };
    if (navigator.clipboard?.writeText) {
      navigator.clipboard.writeText(link).then(done, () => setError(`Không chép được. Liên kết: ${link}`));
    } else {
      setError(`Liên kết: ${link}`);
    }
  }

  return (
    <Panel
      title={title ? `Chia sẻ “${title}”` : "Chia sẻ trang"}
      onClose={onClose}
      footer={
        <div className="vn-share-footer">
          <button type="button" className="vn-share-copy" onClick={copyLink}>
            <Icon as={copied ? Check : Link2} />
            {copied ? "Đã chép liên kết" : "Sao chép liên kết"}
          </button>
          <button type="button" className="is-primary" onClick={onClose}>
            Xong
          </button>
        </div>
      }
    >
      <div className="vn-share">
        {error ? <p className="vn-error" role="alert">{error}</p> : null}
        <InviteBox
          members={members.filter((member) => !listed.has(member.id) && member.id !== me)}
          busy={busy}
          onInvite={(subject, role, label) =>
            api.inviteToPage(page, subject, role).then((result) => {
              void reload();
              onChanged(
                result.status === "granted"
                  ? `Đã chia sẻ trang cho ${label}.`
                  : `Đã gửi lời mời tới ${label}. Người đó thấy trang sau khi bấm chấp nhận.`,
              );
            })
          }
          onError={setError}
        />

        {permissions === null ? (
          <p className="vn-hint">Đang đọc quyền…</p>
        ) : (
          <>
            <section aria-labelledby="vn-share-people">
              <h3 id="vn-share-people" className="vn-share-label">Người có quyền</h3>
              <ul className="vn-share-people">
                {people.map((person) => {
                  const name = displayName(person.subject);
                  const self = person.id === me;
                  return (
                    <li key={person.id}>
                      <span className="vn-avatar" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
                      <span className="vn-share-who">
                        <span className="vn-share-name">
                          {name}
                          {self ? <span className="vn-hint"> (bạn)</span> : null}
                          {person.guest ? <span className="vn-share-badge">Khách</span> : null}
                        </span>
                        {!person.explicit ? <span className="vn-hint">Theo trang cha</span> : null}
                      </span>
                      {self ? (
                        <span className="vn-share-role-text">{pageRoleLabel(person.role)}</span>
                      ) : (
                        <>
                          <RoleSelect
                            label={`Quyền của ${name}`}
                            value={person.role}
                            disabled={busy}
                            onChange={(role) => void act(api.grant(page, person.id, role), `Đã đổi quyền của ${name}.`)}
                          />
                          {person.explicit ? (
                            <button
                              type="button"
                              className="vn-icon-button"
                              aria-label={`Gỡ quyền của ${name}`}
                              title="Gỡ quyền"
                              disabled={busy}
                              onClick={() => void act(api.revoke(page, person.id), `Đã gỡ quyền của ${name}.`)}
                            >
                              <Icon as={X} />
                            </button>
                          ) : (
                            <span className="vn-share-spacer" />
                          )}
                        </>
                      )}
                    </li>
                  );
                })}
                {pending.map((invitation) => {
                  const name = displayName(invitation.subject);
                  return (
                    <li key={`invite-${invitation.id}`} className="is-pending">
                      <span className="vn-avatar is-mail" aria-hidden="true"><Icon as={Mail} size={14} /></span>
                      <span className="vn-share-who">
                        <span className="vn-share-name">{name}</span>
                        <span className="vn-hint">Đang chờ chấp nhận · {pageRoleLabel(invitation.page_role)}</span>
                      </span>
                      <button
                        type="button"
                        className="vn-link-button"
                        disabled={busy}
                        onClick={() => void act(api.revokeInvitation(invitation.id), `Đã huỷ lời mời tới ${name}.`)}
                      >
                        Huỷ lời mời
                      </button>
                    </li>
                  );
                })}
              </ul>
            </section>

            <GeneralAccess
              permissions={permissions}
              workspaceName={workspaceName}
              busy={busy}
              onSet={(role) =>
                act(
                  api.setGeneralAccess(page, role),
                  role ? `Mọi người trong không gian giờ có quyền ${pageRoleLabel(role).toLowerCase()}.` : "Chỉ người được mời mới mở được trang.",
                )
              }
              onInherit={(inherit) =>
                act(
                  api.setInheritance(page, inherit),
                  inherit ? "Trang theo lại quyền của trang cha." : "Đã tách quyền khỏi trang cha. Ai đang mở được vẫn mở được.",
                )
              }
            />
          </>
        )}
        <PublishSection page={page} onChanged={onChanged} />
      </div>
    </Panel>
  );
}

function RoleSelect({
  label,
  value,
  disabled,
  onChange,
}: {
  label: string;
  value: PageRole;
  disabled?: boolean;
  onChange: (role: PageRole) => void;
}) {
  return (
    <select
      className="vn-role-select"
      aria-label={label}
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(event.target.value as PageRole)}
    >
      {ROLES.map((role) => (
        <option key={role.value} value={role.value} title={role.hint}>
          {role.label}
        </option>
      ))}
    </select>
  );
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/**
 * Ô mời: gõ tên thì gợi ý thành viên chưa có quyền (không dấu cũng khớp), gõ email thì mời người
 * ngoài. Phím ↑/↓ chọn gợi ý, Enter chọn rồi mời.
 */
function InviteBox({
  members,
  busy,
  onInvite,
  onError,
}: {
  members: WorkspaceMember[];
  busy: boolean;
  onInvite: (subject: string, role: PageRole, label: string) => Promise<void>;
  onError: (message: string | null) => void;
}) {
  const [text, setText] = useState("");
  const [role, setRole] = useState<PageRole>("editor");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [sending, setSending] = useState(false);
  const box = useRef<HTMLInputElement>(null);

  const suggestions = useMemo(
    () => (text.trim() ? members.filter((member) => matchesWords(text, displayName(member.subject))).slice(0, 6) : members.slice(0, 6)),
    [members, text],
  );
  const wanted = text.trim();
  const isEmail = EMAIL.test(wanted);
  const showList = open && suggestions.length > 0;

  function send(subject: string, label: string) {
    setSending(true);
    onError(null);
    onInvite(subject, role, label)
      .then(() => {
        setText("");
        setOpen(false);
      })
      .catch((reason: unknown) => onError(reason instanceof Error ? reason.message : String(reason)))
      .finally(() => setSending(false));
  }

  function submit() {
    const picked = showList ? suggestions[active] : undefined;
    if (picked) return send(picked.subject, displayName(picked.subject));
    const exact = members.find((member) => displayName(member.subject).toLowerCase() === wanted.toLowerCase());
    if (exact) return send(exact.subject, displayName(exact.subject));
    if (wanted) return send(wanted, wanted);
  }

  return (
    <form
      className="vn-share-invite"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className="vn-share-combo">
        <input
          ref={box}
          role="combobox"
          aria-label="Thêm người: tên thành viên hoặc email"
          aria-expanded={showList}
          aria-controls="vn-share-suggest"
          aria-activedescendant={showList ? `vn-share-opt-${active}` : undefined}
          placeholder="Thêm người: tên hoặc email"
          value={text}
          disabled={busy || sending}
          autoComplete="off"
          onFocus={() => setOpen(true)}
          onBlur={() => window.setTimeout(() => setOpen(false), 120)}
          onChange={(event) => {
            setText(event.target.value);
            setActive(0);
            setOpen(true);
          }}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "ArrowDown" && showList) {
              event.preventDefault();
              setActive((index) => (index + 1) % suggestions.length);
            } else if (event.key === "ArrowUp" && showList) {
              event.preventDefault();
              setActive((index) => (index - 1 + suggestions.length) % suggestions.length);
            } else if (event.key === "Escape" && showList) {
              event.preventDefault();
              event.stopPropagation();
              setOpen(false);
            }
          }}
        />
        {showList ? (
          <ul id="vn-share-suggest" className="vn-share-suggest" role="listbox" aria-label="Thành viên trong không gian">
            {suggestions.map((member, index) => {
              const name = displayName(member.subject);
              return (
                <li
                  key={member.id}
                  id={`vn-share-opt-${index}`}
                  role="option"
                  aria-selected={index === active}
                  onMouseDown={(event) => event.preventDefault()}
                  onMouseEnter={() => setActive(index)}
                  onClick={() => send(member.subject, name)}
                >
                  <span className="vn-avatar" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
                  <span>{name}</span>
                  {member.role === "guest" ? <span className="vn-share-badge">Khách</span> : null}
                </li>
              );
            })}
          </ul>
        ) : null}
      </div>
      <RoleSelect label="Quyền cho người được mời" value={role} disabled={busy || sending} onChange={setRole} />
      <button type="submit" className="is-primary" disabled={busy || sending || !wanted}>
        {sending ? "Đang mời…" : "Mời"}
      </button>
      {wanted && isEmail && !suggestions.length ? (
        <p className="vn-hint vn-share-note">
          Người ngoài không gian nhận lời mời qua email đăng nhập; chấp nhận xong họ chỉ thấy trang này và trang con.
        </p>
      ) : null}
    </form>
  );
}

/** Quyền chung: chỉ người được mời, hoặc mọi thành viên không gian với một mức quyền. */
function GeneralAccess({
  permissions,
  workspaceName,
  busy,
  onSet,
  onInherit,
}: {
  permissions: PagePermissions;
  workspaceName: string;
  busy: boolean;
  onSet: (role: PageRole | null) => void;
  onInherit: (inherit: boolean) => void;
}) {
  const general = permissions.general ?? null;
  const everyone = general !== null;
  const space = workspaceName ? `“${workspaceName}”` : "không gian";
  const count = permissions.member_count;
  return (
    <section aria-labelledby="vn-share-general">
      <h3 id="vn-share-general" className="vn-share-label">Quyền chung</h3>
      <div className="vn-share-general">
        <span className={`vn-share-general-icon${everyone ? " is-open" : ""}`} aria-hidden="true">
          <Icon as={everyone ? Building2 : Lock} />
        </span>
        <div className="vn-share-who">
          <select
            className="vn-share-general-select"
            aria-label="Ai mở được trang này"
            value={everyone ? "workspace" : "invited"}
            disabled={busy}
            onChange={(event) => onSet(event.target.value === "workspace" ? (general?.role ?? "viewer") : null)}
          >
            <option value="invited">Chỉ người được mời</option>
            <option value="workspace">Mọi người trong {space}</option>
          </select>
          <span className="vn-hint">
            {everyone
              ? `${count !== undefined ? `${count} thành viên` : "Mọi thành viên"} mở được trang này${general?.inherited ? ` (theo trang “${general.from_title}”)` : ""}. Khách không tính.`
              : "Chỉ những người ở trên mở được trang này."}
          </span>
        </div>
        {everyone && general ? (
          <RoleSelect label="Quyền của mọi thành viên" value={general.role} disabled={busy} onChange={(role) => onSet(role)} />
        ) : null}
      </div>
      {permissions.parent ? (
        <label className="vn-share-inherit">
          <input
            type="checkbox"
            checked={permissions.inherit}
            disabled={busy}
            onChange={(event) => onInherit(event.target.checked)}
          />
          <span>
            Theo quyền của trang cha “{permissions.parent.title}”
            <span className="vn-hint">
              {permissions.inherit
                ? " — ai mở được trang cha thì mở được trang này."
                : " — đã tách riêng; đổi quyền ở trang cha không ảnh hưởng trang này."}
            </span>
          </span>
        </label>
      ) : null}
    </section>
  );
}
