import {
  AppWindow,
  BellPlus,
  Calculator,
  CalendarDays,
  ClipboardList,
  Coffee,
  FolderSearch,
  Globe,
  Inbox,
  LayoutDashboard,
  Info,
  ListTodo,
  Lock,
  type LucideIcon,
  MonitorDown,
  Moon,
  Move,
  Power,
  RotateCw,
  Scissors,
  Settings,
  Settings2,
  Sun,
  Timer,
  Volume2,
  VolumeX,
} from "lucide-react";
import { memo, useEffect, useRef } from "react";
import type { Action, Row } from "../../utils/palette";
import { AppImage } from "../common/AppImage";
import { tileId } from "./AppTile";

function iconOf(action: Action): LucideIcon {
  switch (action.kind) {
    case "copy":
      return Calculator;
    case "window":
      return AppWindow;
    case "timer":
      return Timer;
    case "volume":
      return Volume2;
    case "brightness":
      return Sun;
    case "mute":
      return action.muted ? VolumeX : Volume2;
    case "awake":
      return Coffee;
    case "power":
      return { lock: Lock, sleep: Moon, restart: RotateCw, shutDown: Power }[action.action];
    case "page":
      return Settings;
    case "place":
      return action.place === "files" ? FolderSearch : Globe;
    case "clipboard":
      return ClipboardList;
    case "todo":
      return action.when && action.when.kind !== "day" ? BellPlus : ListTodo;
    case "todoList":
      return CalendarDays;
    case "explain":
      return Info;
    case "shelf":
      return Inbox;
    case "screenshot":
      return Scissors;
    case "showDesktop":
      return MonitorDown;
    case "hub":
      return LayoutDashboard;
    case "editDock":
      return Move;
    case "settings":
      return Settings2;
  }
}

interface ActionRowProps {
  row: Row;
  index: number;
  total: number;
  selected: boolean;
  /** It was chosen once and waits to be chosen again. */
  asking: boolean;
  onChoose: (row: Row) => void;
}

/** An answer, a window or a command in the launcher. */
export const ActionRow = memo(function ActionRow({ row, index, total, selected, asking, onChoose }: ActionRowProps) {
  const element = useRef<HTMLDivElement>(null);
  const Icon = iconOf(row.action);
  const answer = row.action.kind === "copy";
  const detail = asking ? "Unsaved work in open programs may be lost" : row.detail;

  useEffect(() => {
    if (selected) element.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <div
      ref={element}
      id={tileId(index)}
      role="option"
      aria-selected={selected}
      aria-posinset={index + 1}
      aria-setsize={total}
      aria-label={[row.title, detail].filter(Boolean).join(", ")}
      className={`flex scroll-my-9 items-center gap-3 rounded-xl px-3 transition-colors duration-100 active:bg-tint/12 ${
        answer ? "h-15" : "h-11"
      } ${selected ? "bg-tint/12" : "hover:bg-tint/7"}`}
      // Keeps the text cursor in the search box.
      onPointerDown={(event) => event.preventDefault()}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => onChoose(row)}
    >
      {row.appId ? (
        <AppImage id={row.appId} size={22} />
      ) : (
        <Icon size={18} strokeWidth={1.75} className={`mx-0.5 shrink-0 ${asking ? "text-warning" : "text-ink-muted"}`} />
      )}
      {answer ? (
        <span className="min-w-0 flex-1">
          <span className="text-ink-muted block truncate text-[11px]">{detail}</span>
          <span className="block truncate text-[20px] leading-6 font-semibold tabular-nums">{row.title}</span>
        </span>
      ) : (
        <>
          <span className="min-w-0 truncate text-[13px]">{row.title}</span>
          <span className={`min-w-0 flex-1 truncate text-[11px] ${asking ? "text-warning" : "text-ink-muted"}`}>
            {detail}
          </span>
        </>
      )}
      {((selected && row.hint) || asking) && (
        <span className="text-ink-muted shrink-0 text-[11px]">
          {asking ? "Enter again to confirm" : `${row.hint} ↵`}
        </span>
      )}
    </div>
  );
});
