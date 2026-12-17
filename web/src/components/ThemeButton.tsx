import { nextTheme, setTheme, THEME_LABEL, useTheme } from "../theme";
import { Icon, MonitorSmartphone, Moon, Sun } from "./icons";

/** Nút Giao diện: bấm để đổi Sáng → Tối → Theo máy. Dùng ở chân thanh bên và màn viết thử. */
export function ThemeButton() {
  const { choice } = useTheme();
  const next = nextTheme(choice);
  const glyph = choice === "light" ? Sun : choice === "dark" ? Moon : MonitorSmartphone;
  return (
    <button
      type="button"
      className="vn-icon-button vn-theme-button"
      aria-label={`Giao diện: ${THEME_LABEL[choice]}. Bấm để chuyển sang ${THEME_LABEL[next]}`}
      title={`Giao diện: ${THEME_LABEL[choice]}`}
      onClick={() => setTheme(next)}
    >
      <Icon as={glyph} />
    </button>
  );
}
