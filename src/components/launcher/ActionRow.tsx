import {
  AppWindow,
  BellPlus,
  Calculator,
  CalendarDays,
  ClipboardList,
  Coffee,
  File,
  FolderOpen,
  FolderSearch,
  Globe,
  Inbox,
  LayoutDashboard,
  Info,
  ListTodo,
  Lock,
  LogOut,
  type LucideIcon,
  MonitorDown,
  Moon,
  Move,
  Power,
  RotateCw,
  Scissors,
  Settings,
  Settings2,
  Snowflake,
  Sun,
  Timer,
  Volume2,
  VolumeX,
} from "lucide-react";
import { memo, useEffect, useRef } from "react";
import { showFile } from "../../stores/launcherActions";
import type { PowerAction } from "../../types/ipc";
import type { Action, Row } from "../../utils/palette";
import { AppImage } from "../common/AppImage";
import { tileId } from "./AppTile";

export const POWER_ICONS: Record<PowerAction, LucideIcon> = {
  lock: Lock,
  sleep: Moon,
  hibernate: Snowflake,
  signOut: LogOut,
  restart: RotateCw,
  shutDown: Power,
};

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
      return POWER_ICONS[action.action];
    case "file":
      return File;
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
  /** The detail goes below the title, for narrow lists. */
  stacked?: boolean;
  onChoose: (row: Row) => void;
}

/** An answer, a window or a command in the launcher. */
export const ActionRow = memo(function ActionRow({ row, index, total, selected, asking, stacked, onChoose }: ActionRowProps) {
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
      className={`group/row flex scroll-my-9 items-center gap-3 rounded-xl px-3 transition-colors duration-100 active:bg-tint/12 ${
        answer ? "h-15" : stacked ? "h-[43px]" : "h-11"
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
      ) : stacked ? (
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[12.5px] leading-4">{row.title}</span>
          <span className="text-ink-muted block truncate text-[11px] leading-4">{detail}</span>
        </span>
      ) : (
        <>
          <span className="min-w-0 truncate text-[13px]">{row.title}</span>
          <span className={`min-w-0 flex-1 truncate text-[11px] ${asking ? "text-warning" : "text-ink-muted"}`}>
            {detail}
          </span>
        </>
      )}
      {row.action.kind === "file" && (
        <button
          type="button"
          tabIndex={-1}
          aria-label={`Show ${row.title} in its folder`}
          title="Show in folder"
          className={`text-ink-muted hover:text-ink grid size-7 shrink-0 place-items-center rounded-md transition duration-100 hover:bg-tint/12 active:scale-90 ${
            selected ? "opacity-100" : "opacity-0 group-hover/row:opacity-100"
          }`}
          onClick={(event) => {
            event.stopPropagation();
            if (row.action.kind === "file") void showFile(row.action.id);
          }}
        >
          <FolderOpen size={15} strokeWidth={1.75} />
        </button>
      )}
      {((selected && row.hint && !stacked) || asking) && (
        <span className="text-ink-muted shrink-0 text-[11px]">
          {asking ? "Enter again to confirm" : `${row.hint} ↵`}
        </span>
      )}
    </div>
  );
});
