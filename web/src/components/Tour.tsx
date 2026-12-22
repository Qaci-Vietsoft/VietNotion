import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

/**
 * Tour hướng dẫn ngay trong app: làm tối nền, khoanh một vùng giao diện và đặt thẻ giải thích
 * cạnh nó. Chuyển bước bằng nút hoặc phím ← →, đóng bằng Esc.
 *
 * Mỗi bước chỉ một phần tử bằng bộ chọn CSS. Phần tử không có trên màn hình lúc mở tour (nút chỉ
 * quản trị viên thấy, thanh bên đang giấu trên điện thoại…) thì bước đó bị bỏ, để số "x / N"
 * luôn đúng với những gì người dùng thật sự đi qua. Bước không có `target` hiện thẻ ở giữa màn hình.
 */
export interface TourStep {
  target?: string;
  title: string;
  body: ReactNode;
}

export type TourName = "app" | "page";

const STORAGE_KEY = "vn-tour-seen";
const GAP = 12;
const PAD = 6;

function readSeen(): Partial<Record<TourName, boolean>> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Partial<Record<TourName, boolean>>;
  } catch {
    return {};
  }
}

/** Người dùng đã đi qua (hoặc đóng) tour này chưa. Không đọc được bộ nhớ thì coi như đã xem, để không làm phiền. */
export function tourSeen(name: TourName): boolean {
  try {
    localStorage.getItem(STORAGE_KEY);
  } catch {
    return true;
  }
  return readSeen()[name] === true;
}

export function markTourSeen(name: TourName) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ ...readSeen(), [name]: true }));
  } catch {
    /* Bộ nhớ bị chặn: lần sau tour tự mở lại, không sao. */
  }
}

/** Phần tử có thật trên màn hình: có kích thước và nằm trong khung nhìn theo chiều ngang. */
function visible(element: Element | null): element is HTMLElement {
  if (!element) return false;
  const rect = element.getBoundingClientRect();
  return rect.width > 0 && rect.height > 0 && rect.right > 0 && rect.left < window.innerWidth;
}

/** Lọc bỏ những bước có `target` mà phần tử không hiện trên màn hình. */
export function availableSteps(steps: TourStep[], root: ParentNode = document): TourStep[] {
  return steps.filter((step) => !step.target || visible(root.querySelector(step.target)));
}

type Box = { top: number; left: number; width: number; height: number };

/** Đặt thẻ dưới vùng khoanh; không đủ chỗ thì lên trên, rồi sang phải, sang trái; luôn nằm trong màn hình. */
export function placeCard(spot: Box | null, card: { width: number; height: number }, view: { width: number; height: number }) {
  const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, Math.max(min, max)));
  if (!spot) {
    return { top: clamp((view.height - card.height) / 2, GAP, view.height - card.height - GAP), left: clamp((view.width - card.width) / 2, GAP, view.width - card.width - GAP) };
  }
  const below = spot.top + spot.height + GAP;
  const above = spot.top - GAP - card.height;
  const right = spot.left + spot.width + GAP;
  const left = spot.left - GAP - card.width;
  const alignX = clamp(spot.left, GAP, view.width - card.width - GAP);
  const alignY = clamp(spot.top, GAP, view.height - card.height - GAP);
  if (below + card.height <= view.height - GAP) return { top: below, left: alignX };
  if (above >= GAP) return { top: above, left: alignX };
  if (right + card.width <= view.width - GAP) return { top: alignY, left: right };
  if (left >= GAP) return { top: alignY, left };
  return { top: clamp(view.height - card.height - GAP, GAP, view.height), left: alignX };
}

export function Tour({ steps, onClose }: { steps: TourStep[]; onClose: () => void }) {
  // Chọn bước ở khung hình sau khi mở, khi giao diện bên dưới đã dựng xong.
  const [list, setList] = useState<TourStep[] | null>(null);
  const [index, setIndex] = useState(0);
  const [spot, setSpot] = useState<Box | null>(null);
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const frame = requestAnimationFrame(() => setList(availableSteps(steps)));
    return () => cancelAnimationFrame(frame);
  }, [steps]);

  const step = list?.[index] ?? null;
  const last = list !== null && index === list.length - 1;

  const measure = useCallback(() => {
    if (!step) return;
    const element = step.target ? document.querySelector(step.target) : null;
    const rect = visible(element) ? element.getBoundingClientRect() : null;
    // Vùng khoanh nới ra PAD mỗi phía nhưng không tràn khỏi màn hình, để viền luôn thấy đủ.
    let box: Box | null = null;
    if (rect) {
      const top = Math.max(3, rect.top - PAD);
      const left = Math.max(3, rect.left - PAD);
      const bottom = Math.min(window.innerHeight - 3, rect.bottom + PAD);
      const right = Math.min(window.innerWidth - 3, rect.right + PAD);
      box = { top, left, width: right - left, height: bottom - top };
    }
    setSpot(box);
    const size = card.current?.getBoundingClientRect();
    setPos(placeCard(box, { width: size?.width ?? 360, height: size?.height ?? 200 }, { width: window.innerWidth, height: window.innerHeight }));
  }, [step]);

  // Đổi bước: cuộn phần tử vào tầm nhìn, đo lại, đưa focus về nút chính.
  useLayoutEffect(() => {
    if (!step) return;
    const element = step.target ? document.querySelector(step.target) : null;
    if (visible(element)) element.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    measure();
    next.current?.focus();
  }, [step, measure]);

  useEffect(() => {
    window.addEventListener("resize", measure);
    window.addEventListener("scroll", measure, true);
    return () => {
      window.removeEventListener("resize", measure);
      window.removeEventListener("scroll", measure, true);
    };
  }, [measure]);

  useEffect(() => {
    if (list !== null && list.length === 0) onClose();
  }, [list, onClose]);

  useEffect(() => {
    if (!list) return;
    const keys = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        if (index < list.length - 1) setIndex(index + 1);
        else onClose();
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        if (index > 0) setIndex(index - 1);
      }
    };
    // Pha capture: phím mũi tên không lọt xuống trình soạn thảo hay danh sách bên dưới.
    window.addEventListener("keydown", keys, true);
    return () => window.removeEventListener("keydown", keys, true);
  }, [list, index, onClose]);

  if (!list || !step) return null;

  return (
    <div className="vn-tour" data-centered={spot ? undefined : "true"}>
      {spot ? (
        <div className="vn-tour-spot" aria-hidden="true" style={{ top: spot.top, left: spot.left, width: spot.width, height: spot.height }} />
      ) : (
        <div className="vn-tour-scrim" aria-hidden="true" />
      )}
      <div
        ref={card}
        className="vn-tour-card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="vn-tour-title"
        aria-describedby="vn-tour-body"
        style={pos ? { top: pos.top, left: pos.left } : { visibility: "hidden" }}
      >
        <div className="vn-tour-top">
          <span className="vn-tour-count">
            {index + 1} / {list.length}
          </span>
          <span className="vn-tour-keys" aria-hidden="true">
            <kbd>←</kbd>
            <kbd>→</kbd> chuyển · <kbd>Esc</kbd> đóng
          </span>
        </div>
        <h2 id="vn-tour-title">{step.title}</h2>
        <div id="vn-tour-body" className="vn-tour-body">
          {step.body}
        </div>
        <div className="vn-tour-actions">
          <button type="button" className="vn-tour-close" onClick={onClose}>
            Đóng
          </button>
          {index > 0 ? (
            <button type="button" className="vn-tour-back" onClick={() => setIndex(index - 1)}>
              Quay lại
            </button>
          ) : null}
          <button
            ref={next}
            type="button"
            className="vn-tour-next"
            onClick={() => (last ? onClose() : setIndex(index + 1))}
          >
            {last ? "Xong" : "Tiếp"}
          </button>
        </div>
      </div>
    </div>
  );
}
