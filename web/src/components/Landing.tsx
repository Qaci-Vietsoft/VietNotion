import { useEffect, useRef, useState } from "react";

import { loadGuestNote } from "../guestNote";
import { GuestNote } from "./GuestNote";
import { Logo } from "./Logo";
import { NetworkBackground } from "./NetworkBackground";
import { SignIn } from "./SignIn";
import { ThemeSwitch } from "./ThemeButton";

/**
 * Phần dành cho người chưa đăng nhập: trang giới thiệu (mặc định) và trang đăng nhập riêng.
 *
 * Chọn theo địa chỉ: `#/dang-nhap` và `#/dang-ky` là trang đăng nhập / đăng ký. Một liên kết tới trang
 * (`#/p/<id>`) cũng mở thẳng trang đăng nhập và **giữ nguyên địa chỉ**, để đăng nhập xong ứng dụng mở
 * đúng trang đó. `#/viet-thu` là màn viết thử không cần tài khoản. Mọi địa chỉ khác là trang giới thiệu.
 */
type Screen = "home" | "signin" | "signup" | "guest";

function screenOf(hash: string): Screen {
  if (hash.startsWith("#/viet-thu")) return "guest";
  if (hash.startsWith("#/dang-ky")) return "signup";
  if (hash.startsWith("#/dang-nhap") || hash.startsWith("#/p/")) return "signin";
  return "home";
}

export function SignedOut({ onSignedIn }: { onSignedIn: (token: string) => void }) {
  const [screen, setScreen] = useState<Screen>(() => screenOf(window.location.hash));
  useEffect(() => {
    const follow = () => {
      const next = screenOf(window.location.hash);
      setScreen((current) => {
        if (current !== next) document.documentElement.scrollTop = 0;
        return next;
      });
    };
    window.addEventListener("hashchange", follow);
    return () => window.removeEventListener("hashchange", follow);
  }, []);

  if (screen === "home") return <Landing />;
  if (screen === "guest") return <GuestNote />;
  return (
    <SignIn
      signup={screen === "signup"}
      onSignedIn={(token) => {
        // Bỏ `#/dang-nhap` khỏi địa chỉ (giữ `#/p/<id>` để mở đúng trang được chia sẻ).
        if (/^#\/dang-(nhap|ky)/.test(window.location.hash)) {
          window.history.replaceState(null, "", window.location.pathname + window.location.search);
        }
        onSignedIn(token);
      }}
    />
  );
}


/* ------------------------------------------------------------------------------------------------
 * Trang giới thiệu. Chỉ nói về tính năng ĐÃ chạy được (đã đối chiếu với mã nguồn ngày 2026-12-16):
 * không nhắc ghi âm, sticky notes, app điện thoại, sửa chung thời gian thực, nhận chữ trong ảnh, và
 * không có bảng giá. Câu hỏi đáp minh hoạ lấy từ nội dung trang mẫu thật (`tools/demo/seed.sql`).
 * ---------------------------------------------------------------------------------------------- */

const REPO = "https://github.com/Qaci-Vietsoft/VietNotion";

/** Các lượt hỏi đáp chạy lần lượt trong khung minh hoạ. */
const DEMO_TURNS = [
  {
    question: "Nghỉ phép thì cần làm gì?",
    answer: "Gửi yêu cầu trước ít nhất 3 ngày làm việc; quản lý trực tiếp duyệt trong 1 ngày làm việc.",
    source: "Quy trình nghỉ phép",
  },
  {
    question: "Tuần đầu nhân viên mới cần làm gì?",
    answer: "Nhận máy và tài khoản, đọc Sổ tay nhân viên, gặp người hướng dẫn.",
    source: "Onboarding nhân viên mới",
  },
  {
    question: "Muốn xin thêm thiết bị thì sao?",
    answer: "Điền phiếu đề nghị, quản lý nhóm xác nhận, bộ phận kỹ thuật kiểm tra kho trước khi mua mới.",
    source: "Quy trình xin thiết bị",
  },
];

const SEARCH_QUERY = "quy trinh nghi phep";
const TYPE_MS = 45;
const HOLD_MS = 3600;

function prefersReducedMotion(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/**
 * Gõ dần từng câu trong `texts`, giữ một lúc rồi sang câu kế tiếp (quay vòng). Tạm dừng thì đứng
 * yên; máy bật "giảm chuyển động" thì hiện ngay cả câu.
 */
function useTyping(texts: string[], paused: boolean) {
  const [index, setIndex] = useState(0);
  const [typed, setTyped] = useState(() => (prefersReducedMotion() ? texts[0].length : 0));
  const full = texts[index];
  const done = typed >= full.length;

  useEffect(() => {
    if (paused) return;
    const timer = window.setTimeout(
      () => {
        if (!done) setTyped((n) => n + 1);
        else if (texts.length > 1 || typed > 0) {
          setIndex((i) => (i + 1) % texts.length);
          setTyped(0);
        }
      },
      done ? HOLD_MS : TYPE_MS,
    );
    return () => window.clearTimeout(timer);
  }, [paused, done, typed, texts.length]);

  return { index, text: full.slice(0, typed), done };
}

/** Thêm lớp `is-in` khi phần tử `.vn-reveal` cuộn vào khung nhìn, để nó hiện dần lên. */
function useReveal<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useEffect(() => {
    const node = ref.current;
    if (!node) return;
    const targets = node.querySelectorAll(".vn-reveal");
    if (typeof IntersectionObserver === "undefined") {
      targets.forEach((el) => el.classList.add("is-in"));
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-in");
            observer.unobserve(entry.target);
          }
        }
      },
      { threshold: 0.12 },
    );
    targets.forEach((el) => observer.observe(el));
    return () => observer.disconnect();
  }, []);
  return ref;
}

/** Cuộn mượt tới một mục trong trang mà không đổi địa chỉ (địa chỉ dùng để chọn màn hình). */
function jump(id: string) {
  return (event: React.MouseEvent) => {
    event.preventDefault();
    document.getElementById(id)?.scrollIntoView({ behavior: prefersReducedMotion() ? "auto" : "smooth", block: "start" });
  };
}

interface Band {
  id: string;
  tone: "dark" | "light";
  eyebrow: string;
  title: string;
  body: string;
  chips?: string[];
  image?: { src: string; alt: string };
  demo?: "chat" | "search" | "viewers";
}

const BANDS: Band[] = [
  {
    id: "hoi-dap",
    tone: "dark",
    eyebrow: "Hỏi VietNotion",
    title: "Hỏi chính ghi chú của bạn, nhận câu trả lời có dẫn nguồn.",
    body: "Mỗi câu trả lời kèm số [1], [2] dẫn về đúng trang đã đọc; không tìm thấy thì nói là không tìm thấy. Ngay trong trang, AI giúp viết tiếp, tóm tắt và dịch.",
    chips: ["Có dẫn nguồn", "Che CCCD, SĐT trước khi gửi AI", "Viết · Tóm tắt · Dịch"],
    image: { src: "/landing/ai.jpg", alt: "Hỏi VietNotion trả lời câu hỏi từ một trang tài liệu, có dẫn nguồn" },
    demo: "chat",
  },
  {
    id: "bang-ve",
    tone: "light",
    eyebrow: "Viết tay & bảng vẽ",
    title: "Phác ý tưởng bằng bút, vẽ sơ đồ trong vài phút.",
    body: "Bảng vẽ toàn màn hình có bút, hình khối, mũi tên, chữ và ảnh. Bật chế độ bút thì chỉ bút cảm ứng mới vẽ, ngón tay dùng để cuộn.",
    chips: ["Chế độ bút", "Hình & mũi tên", "Chèn ảnh"],
    image: { src: "/landing/canvas.jpg", alt: "Sơ đồ luồng duyệt nghỉ phép vẽ trên bảng vẽ" },
  },
  {
    id: "chia-se",
    tone: "dark",
    eyebrow: "Chia sẻ & duyệt",
    title: "Chia sẻ đúng người, duyệt đúng quy trình.",
    body: "Bốn mức quyền từ chỉ xem tới toàn quyền; trang con theo quyền trang cha. Bình luận và gọi tên bằng @, gửi duyệt, xem lại từng phiên bản cũ và biết ai đang mở trang.",
    chips: ["4 mức quyền", "Bình luận @", "Lịch sử phiên bản"],
    image: { src: "/landing/share.jpg", alt: "Hộp thoại chia sẻ trang Quy trình nghỉ phép" },
    demo: "viewers",
  },
  {
    id: "du-lieu",
    tone: "light",
    eyebrow: "Cơ sở dữ liệu",
    title: "Một bảng dữ liệu, sáu cách nhìn.",
    body: "Bảng, kanban, danh sách, lịch, thư viện và dòng thời gian trên cùng một dữ liệu. Lọc, sắp xếp, nhóm, công thức, và tự động báo khi trạng thái đổi.",
    chips: ["Kanban", "Lịch", "Tự động hoá"],
    image: { src: "/landing/database.jpg", alt: "Bảng dữ liệu dạng kanban" },
  },
  {
    id: "mau",
    tone: "dark",
    eyebrow: "Mẫu & nhập dữ liệu",
    title: "45 mẫu tiếng Việt, mang dữ liệu cũ sang dễ dàng.",
    body: "Kế hoạch tuần, theo dõi thói quen, biên bản họp… chia theo 9 nhóm. Nhập từ Notion, Word, Markdown hay CSV; xuất ra Markdown, HTML, PDF hoặc cả không gian thành tệp ZIP.",
    chips: ["Notion", "Word", "Markdown · CSV"],
    image: { src: "/landing/templates.jpg", alt: "Thư viện mẫu tiếng Việt" },
  },
  {
    id: "tim-kiem",
    tone: "light",
    eyebrow: "Tìm kiếm",
    title: "Gõ không dấu vẫn tìm ra.",
    body: "VietNotion hiểu tiếng Việt: gõ “quy trinh nghi phep” vẫn ra “Quy trình nghỉ phép”, rồi nhảy thẳng tới đoạn khớp.",
    demo: "search",
  },
];

const STRENGTHS = [
  { title: "Tiếng Việt từ gốc", body: "Giao diện, mẫu và tìm kiếm đều làm cho tiếng Việt; gõ không dấu vẫn đúng." },
  { title: "Che dữ liệu cá nhân", body: "Căn cước, số điện thoại, mã số thuế… được che trước khi tới AI; bạn xem được đúng phần đã gửi." },
  { title: "Mã nguồn mở", body: "Giấy phép MIT, xem được toàn bộ mã nguồn." },
  { title: "Dữ liệu là của bạn", body: "Xuất cả không gian ra Markdown, HTML, PDF hoặc ZIP bất cứ lúc nào." },
];

function ChatDemo({ paused }: { paused: boolean }) {
  const typing = useTyping(
    DEMO_TURNS.map((t) => t.question),
    paused,
  );
  const turn = DEMO_TURNS[typing.index];
  return (
    <div className="vn-landing-chat vn-float" aria-hidden="true">
      <strong>✦ Hỏi VietNotion</strong>
      <p className="vn-landing-question">
        {typing.text}
        {!typing.done ? <span className="vn-caret" /> : null}
      </p>
      <div className={`vn-landing-answer${typing.done ? " is-shown" : ""}`} key={typing.index}>
        <p>
          {turn.answer} <sup>[1]</sup>
        </p>
        <span>Nguồn: {turn.source}</span>
      </div>
    </div>
  );
}

function SearchDemo({ paused }: { paused: boolean }) {
  const typing = useTyping([SEARCH_QUERY], paused);
  return (
    <div className="vn-landing-search" aria-hidden="true">
      <div className="vn-landing-search-box">
        <span className="vn-landing-search-icon">⌕</span>
        {typing.text}
        {!typing.done ? <span className="vn-caret" /> : null}
      </div>
      <ul className={typing.done ? "is-shown" : ""}>
        <li>
          <b>
            <mark>Quy trình nghỉ phép</mark>
          </b>
          <span>Gửi yêu cầu trước ít nhất 3 ngày làm việc</span>
        </li>
        <li>
          <b>
            <mark>Quy trình</mark> xin thiết bị
          </b>
          <span>Điền phiếu đề nghị, nêu rõ lý do và cấu hình cần</span>
        </li>
        <li>
          <b>Sổ tay nhân viên</b>
          <span>… xem trang <mark>Quy trình nghỉ phép</mark></span>
        </li>
      </ul>
    </div>
  );
}

function FeatureBand({ band, index, paused }: { band: Band; index: number; paused: boolean }) {
  return (
    <section id={band.id} className={`vn-band vn-band-${band.tone}${index % 2 ? " is-flipped" : ""}`}>
      <div className="vn-band-inner">
        <div className="vn-band-media vn-reveal">
          {band.image ? (
            <div className="vn-band-shot">
              <img src={band.image.src} alt={band.image.alt} loading="lazy" decoding="async" />
            </div>
          ) : null}
          {band.demo === "chat" ? <ChatDemo paused={paused} /> : null}
          {band.demo === "search" ? <SearchDemo paused={paused} /> : null}
          {band.demo === "viewers" ? (
            <div className="vn-landing-viewers vn-float" aria-hidden="true">
              <i>A</i>
              <i>B</i>
              <i>C</i>
              <span>đang xem trang này</span>
            </div>
          ) : null}
          {/* Dải có khung chat thì khung chat đã là minh hoạ chính: chỉ giữ một chip để không che nhau. */}
          {band.chips?.slice(0, band.demo === "chat" ? 1 : 3).map((chip, i) => (
            <span key={chip} className={`vn-chip vn-chip-${i} vn-float`}>
              {chip}
            </span>
          ))}
        </div>
        <div className="vn-band-copy vn-reveal">
          <p className="vn-eyebrow">{band.eyebrow}</p>
          <h2>{band.title}</h2>
          <p>{band.body}</p>
        </div>
      </div>
    </section>
  );
}

/** Nút chính mở màn viết thử, không cần tài khoản; đang có ghi chú nháp trong tab thì mời viết tiếp. */
function Cta({ className = "" }: { className?: string }) {
  const draft = loadGuestNote() !== null;
  return (
    <div className={`vn-landing-cta ${className}`}>
      <a className="vn-btn vn-btn-primary" href="#/viet-thu">
        {draft ? "Tiếp tục ghi chú nháp" : "Viết thử ngay"}
      </a>
      <a className="vn-btn vn-btn-outline" href="#/dang-nhap">
        Đăng nhập
      </a>
    </div>
  );
}

export function Landing() {
  const [paused, setPaused] = useState(() => prefersReducedMotion());
  const root = useReveal<HTMLDivElement>();

  return (
    <div className="vn-landing" ref={root} data-paused={paused || undefined}>
      <NetworkBackground paused={paused} />
      <header className="vn-landing-nav">
        <div className="vn-landing-nav-inner">
          <a className="vn-landing-logo" href="#/">
            <Logo size={30} /> VietNotion
          </a>
          <nav aria-label="Trang giới thiệu">
            <a href="#tinh-nang" onClick={jump("tinh-nang")}>
              Tính năng
            </a>
            <a href="#ung-dung" onClick={jump("ung-dung")}>
              Ứng dụng
            </a>
            <ThemeSwitch />
            <a className="vn-btn vn-btn-primary vn-btn-sm" href="#/dang-nhap">
              Đăng nhập
            </a>
          </nav>
        </div>
      </header>

      <main>
        <section className="vn-hero">
          <div className="vn-hero-copy">
            <p className="vn-hero-brand">VietNotion</p>
            <h1>Sổ tay cho bạn và cả nhóm</h1>
            <p className="vn-hero-lead">
              Ghi chú, tài liệu, bảng dữ liệu và bảng vẽ ở cùng một nơi, dùng một mình hay cùng cả nhóm. Hỏi VietNotion
              trả lời ngay từ chính ghi chú của bạn, có dẫn nguồn.
            </p>
            <Cta />
            <p className="vn-hero-note">Viết thử không cần tài khoản · Miễn phí trong giai đoạn thử nghiệm.</p>
          </div>
          <div className="vn-hero-visual" aria-hidden="true">
            <div className="vn-laptop">
              <div className="vn-laptop-screen">
                <img src="/landing/home.jpg" alt="" width={1600} height={1000} decoding="async" />
              </div>
              <div className="vn-laptop-base" />
            </div>
            <div className="vn-hero-card vn-float">
              <img src="/landing/canvas.jpg" alt="" decoding="async" />
            </div>
            <span className="vn-chip vn-hero-chip vn-float">✦ Hỏi VietNotion</span>
          </div>
        </section>

        <div id="tinh-nang">
          {BANDS.map((band, index) => (
            <FeatureBand band={band} index={index} paused={paused} key={band.id} />
          ))}
        </div>

        <section id="ung-dung" className="vn-band vn-band-dark">
          <div className="vn-band-inner">
            <div className="vn-band-media vn-reveal">
              <div className="vn-laptop">
                <div className="vn-laptop-screen">
                  <img src="/landing/editor.jpg" alt="Trình soạn thảo VietNotion với menu lệnh" loading="lazy" decoding="async" />
                </div>
                <div className="vn-laptop-base" />
              </div>
            </div>
            <div className="vn-band-copy vn-reveal">
              <p className="vn-eyebrow">Ứng dụng</p>
              <h2>Dùng ở đâu cũng được.</h2>
              <ul className="vn-band-points vn-band-points-lg">
                <li>Ứng dụng desktop cho Windows và macOS</li>
                <li>Mở ngay trên trình duyệt, cả trên điện thoại</li>
                <li>Mất mạng vẫn đọc và sửa trang đã mở; có mạng lại tự đồng bộ</li>
              </ul>
            </div>
          </div>
        </section>

        <section className="vn-strengths">
          <h2 className="vn-reveal">Vì sao chọn VietNotion</h2>
          <div className="vn-strengths-grid">
            {STRENGTHS.map((item, index) => (
              <article className="vn-reveal" style={{ transitionDelay: `${index * 80}ms` }} key={item.title}>
                <h3>{item.title}</h3>
                <p>{item.body}</p>
              </article>
            ))}
          </div>
        </section>

        <section className="vn-final vn-reveal">
          <h2>Bắt đầu ghi chú ngay hôm nay.</h2>
          <Cta className="is-center" />
          <p className="vn-hero-note">Viết thử không cần tài khoản · Miễn phí trong giai đoạn thử nghiệm.</p>
        </section>
      </main>

      <footer className="vn-foot">
        <div className="vn-foot-cols">
          <div>
            <h3>Sản phẩm</h3>
            <a href="#tinh-nang" onClick={jump("tinh-nang")}>
              Tính năng
            </a>
            <a href="#ung-dung" onClick={jump("ung-dung")}>
              Ứng dụng
            </a>
            <a href="#mau" onClick={jump("mau")}>
              Mẫu
            </a>
          </div>
          <div>
            <h3>Tài nguyên</h3>
            <a href={`${REPO}/blob/main/PRIVACY.md`} target="_blank" rel="noreferrer">
              Quyền riêng tư
            </a>
            <a href={REPO} target="_blank" rel="noreferrer">
              Mã nguồn
            </a>
          </div>
          <div>
            <h3>Tài khoản</h3>
            <a href="#/dang-nhap">Đăng nhập</a>
            <a href="#/dang-ky">Tạo tài khoản</a>
          </div>
        </div>
        <div className="vn-foot-bar">
          <span>© VietSoft · VietNotion</span>
          <span>Giấy phép MIT</span>
        </div>
      </footer>

      <button
        type="button"
        className="vn-landing-pause"
        aria-pressed={paused}
        aria-label={paused ? "Chạy tiếp hiệu ứng" : "Tạm dừng hiệu ứng"}
        title={paused ? "Chạy tiếp hiệu ứng" : "Tạm dừng hiệu ứng"}
        onClick={() => setPaused((p) => !p)}
      >
        {paused ? "▶" : "❚❚"}
      </button>
    </div>
  );
}
