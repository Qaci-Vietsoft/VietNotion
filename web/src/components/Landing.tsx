import { useEffect, useState } from "react";

import { loadGuestNote } from "../guestNote";
import { GuestNote } from "./GuestNote";
import { HeroNote } from "./HeroNote";
import { Globe, Icon, Laptop, Smartphone } from "./icons";
import { Logo } from "./Logo";
import { SignIn } from "./SignIn";
import { SkipLink } from "./SkipLink";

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
 * Trang giới thiệu. Chỉ nói về tính năng ĐÃ chạy được (đối chiếu với mã nguồn và PRIVACY.md ngày
 * 2026-12-26): không bảng giá, không lời chứng thực, không số người dùng, không "app điện thoại"
 * (điện thoại dùng bản web, thêm vào màn hình chính).
 *
 * Bố cục: phần mở đầu là ô viết thử thật (đúng trình soạn thảo của app), ngay dưới là cùng một
 * ghi chú chụp thật trên máy tính và điện thoại. Không hiệu ứng trang trí: sản phẩm tự chứng minh.
 * ---------------------------------------------------------------------------------------------- */

const REPO = "https://github.com/Qaci-Vietsoft/VietNotion";

/** Những việc làm hằng ngày, mỗi dòng một điều có thật trong app. */
const EVERYDAY = [
  {
    title: "Gõ không dấu vẫn tìm ra",
    body: "Gõ “ke hoach tet” là ra “Kế hoạch Tết”, rồi nhảy thẳng tới đoạn khớp.",
  },
  {
    title: "45 mẫu tiếng Việt",
    body: "Kế hoạch tuần, sổ chi tiêu, theo dõi thói quen, biên bản họp, chia theo 9 nhóm.",
  },
  {
    title: "Mang ghi chú cũ sang",
    body: "Nhập từ Word, Markdown, Notion hay CSV. Xuất ra Markdown, HTML, PDF bất cứ lúc nào.",
  },
  {
    title: "Làm cùng người khác",
    body: "Chia sẻ một trang cho gia đình hay đồng nghiệp, bốn mức quyền từ chỉ xem tới toàn quyền, bình luận và gọi tên bằng @.",
  },
  {
    title: "Hỏi trên chính ghi chú của bạn",
    body: "Khi bật trợ lý AI: câu trả lời ghi rõ lấy từ trang nào; tên, số căn cước, số điện thoại được che trước khi gửi.",
  },
  {
    title: "Riêng tư từ đầu",
    body: "Trang mới chỉ mình bạn thấy. Không quảng cáo, không bán dữ liệu. Mã nguồn mở, giấy phép MIT.",
  },
];

const PLACES = [
  { icon: Laptop, title: "Máy tính", body: "Ứng dụng cho Windows và macOS, cài từ cửa hàng VietSoft." },
  { icon: Globe, title: "Trình duyệt", body: "Mở trang này là dùng được, không cần cài gì thêm." },
  {
    icon: Smartphone,
    title: "Điện thoại",
    body: "Mở trên trình duyệt điện thoại, chọn “Thêm vào màn hình chính” để lần sau mở bằng một chạm.",
  },
];

/** Cuộn tới một mục trong trang mà không đổi địa chỉ (địa chỉ dùng để chọn màn hình). */
function jump(id: string) {
  return (event: React.MouseEvent) => {
    event.preventDefault();
    const reduce = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    document.getElementById(id)?.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "start" });
  };
}

/** Nút chính mở màn viết thử; đang có ghi chú nháp trong tab thì mời viết tiếp. */
function Cta() {
  const draft = loadGuestNote() !== null;
  return (
    <div className="vn-landing-cta">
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
  return (
    <div className="vn-landing">
      <SkipLink target="noi-dung" />
      <header className="vn-landing-nav">
        <div className="vn-landing-nav-inner">
          <a className="vn-landing-logo" href="#/">
            <Logo size={28} />
            VietNotion
          </a>
          <nav aria-label="Trang giới thiệu">
            <a className="vn-landing-link" href="#hai-man-hinh" onClick={jump("hai-man-hinh")}>
              Máy tính và điện thoại
            </a>
            <a className="vn-landing-link" href="#tinh-nang" onClick={jump("tinh-nang")}>
              Tính năng
            </a>
            <a className="vn-btn vn-btn-outline vn-btn-sm" href="#/dang-nhap">
              Đăng nhập
            </a>
          </nav>
        </div>
      </header>

      <main id="noi-dung">
        <section className="vn-hero" aria-labelledby="vn-hero-title">
          <div className="vn-hero-copy">
            <h1 id="vn-hero-title">Ghi chú tiếng Việt, trên máy tính và điện thoại</h1>
            <p className="vn-hero-lead">
              Viết ngay vào trang bên cạnh, không cần tài khoản. Đăng nhập khi muốn lưu, rồi mở lại ở máy nào cũng được.
            </p>
            <p className="vn-hero-meta">Miễn phí trong giai đoạn thử nghiệm · Mã nguồn mở</p>
          </div>
          <HeroNote />
        </section>

        <section id="hai-man-hinh" className="vn-two" aria-labelledby="vn-two-title">
          <div className="vn-two-head">
            <h2 id="vn-two-title">Cùng một ghi chú, ở bàn làm việc và trong túi áo</h2>
            <p>
              Viết dài trên máy tính, mở lại trên điện thoại để tích việc đã xong. Mất mạng vẫn đọc và sửa được trang đã mở;
              có mạng lại tự đồng bộ.
            </p>
          </div>
          <div className="vn-two-shots">
            <figure className="vn-two-desktop">
              <img
                src="/landing/may-tinh.webp"
                width={2560}
                height={1600}
                loading="eager"
                decoding="async"
                alt="Trang “Việc tuần này” trên máy tính: thanh bên có các trang Sổ chi tiêu, Kế hoạch Tết, Công thức nấu ăn; nội dung gồm việc cần làm, danh sách đi chợ và ghi nhớ."
              />
              <figcaption>Máy tính: thanh bên, kéo thả, phím tắt.</figcaption>
            </figure>
            <figure className="vn-two-phone">
              <img
                src="/landing/dien-thoai.webp"
                width={780}
                height={1688}
                loading="eager"
                decoding="async"
                alt="Cùng trang “Việc tuần này” trên điện thoại, chữ to, việc đã xong được gạch ngang."
              />
              <figcaption>Điện thoại: mở nhanh, tích việc, ghi vội.</figcaption>
            </figure>
          </div>
        </section>

        <section id="tinh-nang" className="vn-everyday" aria-labelledby="vn-everyday-title">
          <h2 id="vn-everyday-title">Những thứ bạn sẽ dùng mỗi ngày</h2>
          <dl>
            {EVERYDAY.map((item) => (
              <div key={item.title}>
                <dt>{item.title}</dt>
                <dd>{item.body}</dd>
              </div>
            ))}
          </dl>
        </section>

        <section id="ung-dung" className="vn-places" aria-labelledby="vn-places-title">
          <h2 id="vn-places-title">Dùng ở đâu</h2>
          <ul>
            {PLACES.map((place) => (
              <li key={place.title}>
                <span className="vn-places-icon">
                  <Icon as={place.icon} size={22} />
                </span>
                <h3>{place.title}</h3>
                <p>{place.body}</p>
              </li>
            ))}
          </ul>
        </section>

        <section className="vn-close" aria-labelledby="vn-close-title">
          <h2 id="vn-close-title">Bắt đầu bằng một trang trống</h2>
          <Cta />
          <p className="vn-hero-meta">Miễn phí trong giai đoạn thử nghiệm.</p>
        </section>
      </main>

      <footer className="vn-foot">
        <div className="vn-foot-inner">
          <span className="vn-foot-brand">
            <Logo size={22} />
            VietNotion · một ứng dụng của VietSoft
          </span>
          <nav aria-label="Liên kết cuối trang">
            <a href={`${REPO}/blob/main/PRIVACY.md`} target="_blank" rel="noreferrer">
              Quyền riêng tư
            </a>
            <a href={REPO} target="_blank" rel="noreferrer">
              Mã nguồn (MIT)
            </a>
            <a href="#/dang-ky">Tạo tài khoản</a>
          </nav>
        </div>
      </footer>
    </div>
  );
}
