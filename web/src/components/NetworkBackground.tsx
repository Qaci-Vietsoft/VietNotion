import { useEffect, useRef } from "react";

/**
 * Nền động cho trang giới thiệu: các điểm trôi chậm, nối với nhau bằng đường mảnh khi lại gần
 * (kiểu chòm sao), dùng 3 màu FPT: cam, xanh dương, xanh lá. Rê chuột thì các điểm gần con trỏ nối
 * về phía con trỏ.
 *
 * Chỉ trang trí: canvas nằm sau nội dung, không nhận chuột, ẩn khỏi trình đọc màn hình. Tạm dừng
 * (nút tạm dừng của trang hoặc máy bật "giảm chuyển động") thì vẽ một khung đứng yên; tab bị ẩn thì
 * ngừng vẽ để không tốn pin.
 */

/** Ba màu FPT. */
export const FPT_COLORS = ["#F37021", "#0E6AB3", "#4CB648"] as const;

interface Dot {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  color: string;
}

/** Khoảng cách tối đa (px CSS) để hai điểm được nối. */
const LINK = 150;
/** Mật độ: một điểm trên mỗi chừng này px² màn hình, có trần để màn lớn không nặng. */
const AREA_PER_DOT = 16000;
const MAX_DOTS = 900;
const MIN_DOTS = 28;

function makeDots(width: number, height: number): Dot[] {
  const count = Math.max(MIN_DOTS, Math.min(MAX_DOTS, Math.round((width * height) / AREA_PER_DOT)));
  return Array.from({ length: count }, (_, i) => {
    const angle = Math.random() * Math.PI * 2;
    const speed = 0.12 + Math.random() * 0.28;
    return {
      x: Math.random() * width,
      y: Math.random() * height,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed,
      r: 1.6 + Math.random() * 2,
      color: FPT_COLORS[i % FPT_COLORS.length],
    };
  });
}

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function NetworkBackground({ paused }: { paused: boolean }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const pausedRef = useRef(paused);
  pausedRef.current = paused;

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return; // môi trường không có canvas (ví dụ khi chạy test)

    let width = 0;
    let height = 0; // chiều cao khung nhìn
    let pageHeight = 0;
    let ratio = 1;
    // Các vùng nền tối (dải tối, chân trang) theo toạ độ trang: đường nối ở đó vẽ đậm hơn cho rõ.
    let darkBands: Array<[number, number]> = [];
    const measureDark = () => {
      const top = window.scrollY;
      darkBands = Array.from(document.querySelectorAll(".vn-band-dark, .vn-foot")).map((el) => {
        const r = el.getBoundingClientRect();
        return [r.top + top, r.bottom + top] as [number, number];
      });
    };
    const inDark = (y: number) => darkBands.some(([a, b]) => y >= a && y <= b); // chiều cao cả trang: các điểm rải trên toàn bộ trang và cuộn theo trang
    let dots: Dot[] = [];
    let frame = 0;
    const pointer = { x: -9999, y: -9999 };
    let dirty = true; // cần vẽ lại dù đang tạm dừng (con trỏ di chuyển, đổi kích thước)
    const rgb = new Map(FPT_COLORS.map((c) => [c, hexToRgb(c)]));
    const dark = () => document.documentElement.getAttribute("data-theme") === "dark" ||
      (!document.documentElement.getAttribute("data-theme") && window.matchMedia?.("(prefers-color-scheme: dark)").matches);

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      ratio = dpr;
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      pageHeight = Math.max(height, document.documentElement.scrollHeight);
      dots = makeDots(width, pageHeight);
      measureDark();
      dirty = true;
    };

    const draw = () => {
      const top = window.scrollY;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, width, height);
      ctx.setTransform(ratio, 0, 0, ratio, 0, -top * ratio);
      const lineAlpha = dark() ? 0.5 : 0.42;
      const dotAlpha = dark() ? 0.95 : 0.8;
      // Chỉ xét các điểm trong khung nhìn (cộng thêm một khoảng nối) để trang dài vẫn nhẹ.
      const visible = dots.filter((d) => d.y > top - LINK && d.y < top + height + LINK);
      for (let i = 0; i < visible.length; i++) {
        const a = visible[i];
        for (let j = i + 1; j < visible.length; j++) {
          const b = visible[j];
          const dx = a.x - b.x;
          const dy = a.y - b.y;
          const d2 = dx * dx + dy * dy;
          if (d2 > LINK * LINK) continue;
          const boost = inDark((a.y + b.y) / 2) ? 1.7 : 1;
          const t = Math.min(1, (1 - Math.sqrt(d2) / LINK) * boost);
          const grad = ctx.createLinearGradient(a.x, a.y, b.x, b.y);
          const [ar, ag, ab] = rgb.get(a.color as (typeof FPT_COLORS)[number])!;
          const [br, bg, bb] = rgb.get(b.color as (typeof FPT_COLORS)[number])!;
          grad.addColorStop(0, `rgba(${ar},${ag},${ab},${t * lineAlpha})`);
          grad.addColorStop(1, `rgba(${br},${bg},${bb},${t * lineAlpha})`);
          ctx.strokeStyle = grad;
          ctx.lineWidth = 1.1;
          ctx.beginPath();
          ctx.moveTo(a.x, a.y);
          ctx.lineTo(b.x, b.y);
          ctx.stroke();
        }
        // Nối về con trỏ chuột.
        const px = a.x - pointer.x;
        const py = a.y - pointer.y;
        const p2 = px * px + py * py;
        if (p2 < (LINK * 1.3) ** 2) {
          const t = 1 - Math.sqrt(p2) / (LINK * 1.3);
          const [r, g, b] = rgb.get(a.color as (typeof FPT_COLORS)[number])!;
          ctx.strokeStyle = `rgba(${r},${g},${b},${t * (lineAlpha + 0.15)})`;
          ctx.beginPath();
          ctx.moveTo(a.x, a.y);
          ctx.lineTo(pointer.x, pointer.y);
          ctx.stroke();
        }
      }
      for (const d of visible) {
        const [r, g, b] = rgb.get(d.color as (typeof FPT_COLORS)[number])!;
        ctx.fillStyle = `rgba(${r},${g},${b},${dotAlpha})`;
        ctx.beginPath();
        ctx.arc(d.x, d.y, d.r, 0, Math.PI * 2);
        ctx.fill();
      }
    };

    const step = () => {
      for (const d of dots) {
        d.x += d.vx;
        d.y += d.vy;
        if (d.x < -20) d.x = width + 20;
        else if (d.x > width + 20) d.x = -20;
        if (d.y < -20) d.y = pageHeight + 20;
        else if (d.y > pageHeight + 20) d.y = -20;
      }
    };

    const loop = () => {
      if (!document.hidden) {
        const moving = !pausedRef.current;
        if (moving) step();
        if (moving || dirty) draw();
        dirty = false;
      }
      frame = window.requestAnimationFrame(loop);
    };

    const onMove = (e: PointerEvent) => {
      pointer.x = e.clientX;
      pointer.y = e.clientY + window.scrollY;
      dirty = true;
    };
    const onLeave = () => {
      pointer.x = -9999;
      pointer.y = -9999;
      dirty = true;
    };

    const onScroll = () => {
      dirty = true;
    };
    const grow = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => {
      const next = Math.max(height, document.documentElement.scrollHeight);
      if (Math.abs(next - pageHeight) > 200) resize();
      else measureDark();
    });
    grow?.observe(document.body);

    resize();
    draw();
    frame = window.requestAnimationFrame(loop);
    window.addEventListener("resize", resize);
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("pointermove", onMove, { passive: true });
    document.addEventListener("pointerleave", onLeave);
    return () => {
      window.cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      window.removeEventListener("scroll", onScroll);
      grow?.disconnect();
      window.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerleave", onLeave);
    };
  }, []);

  return <canvas ref={canvasRef} className="vn-network" aria-hidden="true" />;
}
