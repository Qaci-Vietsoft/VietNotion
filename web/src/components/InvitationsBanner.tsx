import { useState } from "react";

import { api, type Invitation } from "../api";
import { displayName, pageRoleLabel } from "./roles";

/**
 * Lời mời đang chờ mình: vào một không gian, hoặc xem một trang. Không ai được đưa vào không
 * gian của người khác khi chưa tự bấm "Chấp nhận".
 */
export function InvitationsBanner({
  invitations,
  onChanged,
  onAccepted,
}: {
  invitations: Invitation[];
  onChanged: () => void;
  onAccepted: (workspace: number, page: number | null, message: string) => void;
}) {
  const [busy, setBusy] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  if (invitations.length === 0) return null;

  function act(invitation: Invitation, accept: boolean) {
    setBusy(invitation.id);
    setError(null);
    (accept
      ? api.acceptInvitation(invitation.id).then((joined) =>
          onAccepted(
            joined.workspace,
            joined.page,
            invitation.page_id
              ? `Đã mở trang “${invitation.page_title ?? ""}” được chia sẻ.`
              : `Đã vào không gian “${joined.workspace_name}”.`,
          ),
        )
      : api.declineInvitation(invitation.id)
    )
      .then(onChanged)
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(null));
  }

  return (
    <section className="vn-invitations" aria-label="Lời mời đang chờ">
      <h2>Lời mời dành cho bạn</h2>
      {error ? <p className="vn-error">{error}</p> : null}
      <ul>
        {invitations.map((invitation) => (
          <li key={invitation.id}>
            <span>
              <strong>{displayName(invitation.invited_by)}</strong>{" "}
              {invitation.page_id ? (
                <>
                  chia sẻ trang <strong>“{invitation.page_title}”</strong> với quyền{" "}
                  <em>{pageRoleLabel(invitation.page_role)}</em>
                </>
              ) : (
                <>
                  mời bạn vào không gian <strong>“{invitation.workspace_name}”</strong>
                  {invitation.workspace_role === "admin" ? " với vai trò quản trị" : ""}
                </>
              )}
            </span>
            <span className="vn-invitations-actions">
              <button type="button" className="vn-primary" disabled={busy !== null} onClick={() => act(invitation, true)}>
                Chấp nhận
              </button>
              <button type="button" disabled={busy !== null} onClick={() => act(invitation, false)}>
                Từ chối
              </button>
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
