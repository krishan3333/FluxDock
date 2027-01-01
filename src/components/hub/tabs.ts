import {
  Bot,
  ChartNoAxesColumn,
  Hourglass,
  Images,
  type LucideIcon,
  Music2,
  NotebookPen,
  SlidersVertical,
  Wrench,
} from "lucide-react";
import { type ComponentType, lazy, type LazyExoticComponent } from "react";
import type { HubTab } from "../../types/ipc";

export interface HubPage {
  tab: HubTab;
  name: string;
  /** What it is for, under the name and in the settings. */
  about: string;
  icon: LucideIcon;
  /** Loaded when it is opened for the first time, so that it costs nothing before. */
  Page: LazyExoticComponent<ComponentType>;
}

export const HUB_PAGES: readonly HubPage[] = [
  { tab: "controls", name: "Controls", about: "The switches you reach for most", icon: SlidersVertical, Page: lazy(() => import("./ControlsPage")) },
  { tab: "music", name: "Music", about: "What is playing, and its words", icon: Music2, Page: lazy(() => import("./MusicPage")) },
  { tab: "notes", name: "Notes", about: "Written down and kept on this computer", icon: NotebookPen, Page: lazy(() => import("./NotesPage")) },
  { tab: "screenTime", name: "Screen time", about: "How long you used each application", icon: Hourglass, Page: lazy(() => import("./ScreenTimePage")) },
  { tab: "activity", name: "Activity", about: "What this computer is busy with", icon: ChartNoAxesColumn, Page: lazy(() => import("./ActivityPage")) },
  { tab: "wallpapers", name: "Wallpapers", about: "Pictures for your desktop", icon: Images, Page: lazy(() => import("./WallpapersPage")) },
  { tab: "tools", name: "Tools", about: "Small jobs, done on this computer", icon: Wrench, Page: lazy(() => import("./ToolsPage")) },
  { tab: "ai", name: "AI", about: "Assistants, one click away in your browser", icon: Bot, Page: lazy(() => import("./AiPage")) },
];
