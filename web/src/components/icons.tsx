/**
 * Bộ biểu tượng dùng chung (Lucide, nét mảnh): thay cho emoji và ký tự đặc biệt, vốn vẽ khác
 * nhau trên mỗi hệ điều hành (Windows hiện emoji màu, Mac hiện kiểu khác) và không theo màu
 * chữ của giao diện sáng/tối. Biểu tượng đứng cạnh chữ chỉ để trang trí nên ẩn khỏi trình đọc
 * màn hình; nút chỉ có biểu tượng phải tự mang `aria-label`.
 */
import type { LucideIcon } from "lucide-react";

export {
  ArrowDownToLine,
  BookOpen,
  Check,
  CheckCheck,
  CircleDot,
  Clock,
  Database,
  FileText,
  History,
  House,
  LayoutGrid,
  LayoutTemplate,
  Link2,
  Menu,
  MessageSquare,
  MoreHorizontal,
  Bell,
  PenLine,
  Plug,
  Save,
  ScrollText,
  Sparkles,
  SquareCheck,
  Table,
  Undo2,
  Upload,
  Users,
  X,
  Zap,
  CalendarDays,
  Columns3,
  GalleryHorizontal,
  GanttChart,
  ArrowLeftRight,
  Calendar,
  Hash,
  Type,
  Sigma,
  FunctionSquare,
  Archive,
  Stamp,
  Plus,
  Trash2,
  Eye,
  ChevronDown,
  CircleHelp,
  ChevronRight,
  ShieldCheck,
  Building2,
  Lock,
  Mail,
  Sun,
  Moon,
  MonitorSmartphone,
  Laptop,
  Globe,
  Smartphone,
  Settings,
} from "lucide-react";

/** Biểu tượng trang trí cạnh chữ: kích thước chuẩn 16px, ẩn khỏi cây trợ năng. */
export function Icon({ as: Glyph, size = 16, className }: { as: LucideIcon; size?: number; className?: string }) {
  return <Glyph size={size} strokeWidth={1.75} aria-hidden="true" focusable="false" className={className} />;
}
