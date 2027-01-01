/** Mirrors the serialised Rust types in `src-tauri/src`. Keep both in step. */

export interface WindowInfo {
  handle: number;
  title: string;
  minimized: boolean;
  active: boolean;
  /** It asked for the user while something else was active. */
  attention: boolean;
}

export interface DockApp {
  /** The application's identifier; one icon per window appends `|handle`. */
  id: string;
  name: string;
  pinned: boolean;
  active: boolean;
  attention: boolean;
  windows: WindowInfo[];
}

export interface DockSnapshot {
  /** From left to right, pinned and running ones mixed. */
  apps: DockApp[];
  /** Applications the user removed from the dock. */
  hidden: LauncherApp[];
}

/** What the Dynamic Island shows by itself. */
export interface IslandPreferences {
  enabled: boolean;
  media: boolean;
  volume: boolean;
  microphone: boolean;
  battery: boolean;
  /** A program starts to use the microphone or the camera. */
  inUse: boolean;
  /** Reads what other programs tell the user. Off until the user asks for it. */
  notifications: boolean;
  capsLock: boolean;
  brightness: boolean;
  /** A paired device connects. */
  bluetooth: boolean;
  bluetoothGone: boolean;
  /** A network is joined or left. */
  wifi: boolean;
}

/** Ranges and defaults live in `src-tauri/src/settings/dock.rs`. */
export interface DockPreferences {
  alwaysOnTop: boolean;
  /** Slides out of the way until the pointer reaches the bottom edge. */
  autoHide: boolean;
  /** What an auto-hiding dock does when an application asks for the user. */
  onAttention: "briefly" | "untilSeen" | "stayHidden";
  hideInFullscreen: boolean;
  alignment: "left" | "center" | "right";
  /** The display the dock is on; `null` means the primary one. */
  display: string | null;
  /** Opens the launcher from anywhere, written like `Ctrl+Alt+Space`. */
  launcherShortcut: string;
  webSearch: "off" | WebPlace;
  /** Remembers what was copied. Off until the user asks for it. */
  clipboard: boolean;
  /** Opens the clipboard history while that is on. */
  clipboardShortcut: string;
  /** These do nothing, and take no keys from other programs, while empty. */
  hubShortcut: string;
  switcherShortcut: string;
  previewShortcut: string;
  /** Alt+Shift+1 to 9 open the applications in the dock. */
  appNumbers: boolean;
  /** The launcher lists files that were opened lately, as Windows keeps them. */
  recentFiles: boolean;
  /** What becomes of a file that is dragged from the shelf into a folder. */
  shelfDrag: "copy" | "move";
  /** Keeps the list of the shelf, encrypted, until the next start. */
  rememberShelf: boolean;
  /** The last duration chosen for the focus timer. */
  timerMinutes: number;

  theme: "system" | "dark" | "light";
  accentSource: "custom" | "wallpaper";
  /** Written like `#a78bfa`. */
  accentColor: string;
  /** Percent. */
  transparency: number;
  blur: boolean;
  dockLayout: "capsules" | "unified" | "fullWidth";
  appBackground: boolean;
  widgetBackground: boolean;
  islandBackground: boolean;
  controlBackground: boolean;
  indicatorStyle: "adaptive" | "dots" | "lines" | "none";
  iconShadow: boolean;
  iconSpacing: number;
  cornerRadius: number;
  dockSize: number;
  iconSize: number;
  bottomMargin: number;

  /** Percent of the normal speed. */
  animationSpeed: number;
  /** How far springs overshoot, in percent. */
  springiness: number;
  magnification: boolean;
  /** Percent of the normal icon size. */
  magnificationScale: number;
  /** Windows' own setting is respected as well. */
  reduceMotion: boolean;

  /** The system widgets to show, in order. */
  widgets: Widget[];
  island: IslandPreferences;
  /** Programs that run in the background. */
  tray: boolean;
  /** Windows' Recycle Bin. */
  bin: boolean;
  /** A thin button at the very end that shows the desktop. */
  desktopCorner: boolean;
  /** `widgets` always has the same order as this. */
  places: Places;
  /** Where to show the weather for. Nothing is asked for while this is `null`. */
  weatherPlace: WeatherPlace | null;
  /** `region` is whatever is usual in the region Windows is set to. */
  temperatureUnit: "region" | "celsius" | "fahrenheit";
  /** Pages of the hub the user does not want. */
  hiddenTabs: HubTab[];
  /** Counts how long each application is used. Off until the user asks for it. */
  screenTime: boolean;
  screenTimeKeep: ScreenTimeKeep;
  /** Asks LRCLIB for the words of what plays. Off until the user wants them. */
  lyrics: boolean;
  /** Shows the line being sung in the island, while `lyrics` is on. */
  lyricsOnIsland: boolean;
  /** Tells of events ten minutes before they begin. */
  calendarReminders: boolean;
  /** Assistants that were moved come first, in this order. */
  assistantOrder: AssistantId[];
  hiddenAssistants: AssistantId[];

  /** Asks a few services for pictures. Off until the user turns it on. */
  onlineWallpapers: boolean;
  /** The section a new wallpaper comes from every day, while the above is on. */
  dailyWallpaper: WallpaperSection | null;
  /** Colours picked from the screen, latest first, written like `#a78bfa`. */
  recentColors: string[];

  launcherButton: boolean;
  /** Applications that are open but not pinned. */
  runningApps: boolean;
  /** One icon per application rather than one per window. */
  groupWindows: boolean;
  /** Counts unread notifications on the icons, once those may be read. */
  badges: boolean;
  middleClick: "newWindow" | "close";
  /** Recent files and tasks in the menu of an application. */
  jumpLists: boolean;

  performanceMode: boolean;
}

/** A page of the hub, the large panel with everything that is not on the dock. */
export type HubTab = "controls" | "music" | "notes" | "screenTime" | "activity" | "wallpapers" | "tools" | "ai";

export type WebPlace = "google" | "bing" | "duckDuckGo";
/** `site` means that the text is an address already. */
export type Place = WebPlace | "files" | "site";

export type PowerAction = "lock" | "sleep" | "hibernate" | "signOut" | "restart" | "shutDown";

/** Something that was copied. */
export interface Clip {
  id: number;
  kind: "text" | "image" | "files";
  /** The beginning of a text, or one path in each line. */
  text: string;
  /** Characters, files or bytes. */
  size: number;
  /** Of a picture, in pixels. */
  width: number;
  height: number;
  /** The program it came from. */
  source: string | null;
  /** Milliseconds since 1970; zero for pins from an earlier session. */
  at: number;
  pinned: boolean;
}

/** What a clock on the wall shows. Months start at 1. */
export interface LocalTime {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
}

type LocalDay = Pick<LocalTime, "year" | "month" | "day">;

/** `day` is only shown on the calendar; the others are reminders. */
export type Due =
  /** Milliseconds since 1970. */
  { kind: "moment"; at: number } | ({ kind: "day" } & LocalDay) | ({ kind: "time" } & LocalTime);

/** `after` counts from the moment it is added. */
export type When = { kind: "after"; seconds: number } | Exclude<Due, { kind: "moment" }>;

export interface Todo {
  id: number;
  text: string;
  due: Due | null;
  done: boolean;
  /** Its time came and the user has not answered yet. */
  ringing: boolean;
}

export interface Todos {
  items: Todo[];
  /** Something the user should know about the list. */
  problem: string | null;
}

export type TodoAction =
  | { kind: "add"; text: string; when: When | null }
  | { kind: "setDone"; id: number; done: boolean }
  /** For ten minutes. */
  | { kind: "snooze"; id: number }
  | { kind: "remove"; id: number }
  | { kind: "clearDone" };

/** A file or folder the user put aside. */
export interface ShelfItem {
  id: number;
  name: string;
  /** Where it is; empty for a whole drive. */
  folder: string;
  kind: "file" | "folder" | "missing";
}

export type Screenshot = "area" | "window";

/** What the desktop around the dock looks like. */
export interface Surroundings {
  /** Windows uses its light theme for the taskbar. */
  light: boolean;
  /** The wallpaper's main colour, if it has one and something needed it. */
  wallpaper: string | null;
  lightBottom: boolean | null;
}

export interface SettingsState {
  launchOnStartup: boolean;
  version: string;
}

export type Widget =
  | "cpu"
  | "memory"
  | "network"
  | "speed"
  | "volume"
  | "microphone"
  | "battery"
  | "language"
  | "clock"
  | "weather";

/** A part of the dock that can be moved. */
export type Piece = Widget | "island" | "launcher" | "apps" | "tray" | "bin" | "controls";

/** Holds every part once, hidden ones too. The sides are the edges of the screen. */
export interface Places {
  left: Piece[];
  center: Piece[];
  right: Piece[];
}

export interface Display {
  id: string;
  /** The number Windows Settings shows for it. */
  number: number;
  width: number;
  height: number;
  primary: boolean;
  /** The dock is on this one. */
  current: boolean;
}

export interface PreferenceSnapshot {
  preferences: DockPreferences;
  revision: number;
  resetRevision: number;
}

export interface DockState extends PreferenceSnapshot {
  snapshot: DockSnapshot;
  /** False when the desktop behind the dock cannot be blurred natively. */
  nativeBackdrop: boolean;
  surroundings: Surroundings;
  displays: Display[];
}

/** A shape the dock occupies, in physical pixels relative to its window. */
export interface Region {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  /** Whether the native blur should be drawn behind this shape. */
  blur: boolean;
}

export interface Volume {
  /** Percent, as Windows shows it. */
  level: number;
  muted: boolean;
}

export interface Media {
  title: string;
  artist: string;
  /** Changes whenever the picture does; `null` without one. */
  artwork: number | null;
  playing: boolean;
  canToggle: boolean;
  canNext: boolean;
  canPrevious: boolean;
  canSeek: boolean;
  /** `null` for players that do not let others change it. */
  shuffle: boolean | null;
  repeat: Repeat | null;
  /** Correct at the moment it was sent. */
  positionMs: number;
  /** `null` for live streams and players that do not report it. */
  durationMs: number | null;
  rate: number;
}

export type Repeat = "off" | "track" | "list";

export type MediaAction =
  | "toggle"
  | "next"
  | "previous"
  /** Milliseconds from the beginning. */
  | { seek: number }
  | { shuffle: boolean }
  | { repeat: Repeat };

export interface FocusTimer {
  phase: "idle" | "running" | "paused" | "finished";
  durationMs: number;
  /** Correct at the moment it was sent. */
  remainingMs: number;
}

export type TimerAction =
  | { kind: "start"; minutes: number }
  | { kind: "pause" }
  | { kind: "resume" }
  | { kind: "reset" };

export interface Battery {
  percent: number;
  pluggedIn: boolean;
}

export interface IslandState {
  /** `null` when there is no such device. */
  volume: Volume | null;
  microphoneMuted: boolean | null;
  media: Media | null;
  timer: FocusTimer;
  inUse: InUse;
  /** The computer is kept from sleeping. */
  awake: boolean;
}

/** The names of the programs that use each. */
export interface InUse {
  microphone: string[];
  camera: string[];
}

/** A Windows notification that arrived lately. */
export interface Notice {
  id: string;
  /** The application to open and whose icon to show, if it is known. */
  app: string | null;
  /** Who sent it. */
  name: string;
  title: string;
  text: string;
}

export interface Notices {
  /** Latest first. */
  notices: Notice[];
  /** The first one is worth showing by itself. */
  news: boolean;
  /** Grows with every change, because events can overtake each other. */
  revision: number;
}

/** `off` means that the user turned off all notifications in Windows. */
export type NotificationAccess = "allowed" | "undecided" | "denied" | "off";

/** Where a live preview goes, in physical pixels relative to the dock window. */
export interface Preview {
  handle: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Size {
  width: number;
  height: number;
}

export interface LauncherApp {
  id: string;
  name: string;
}

/** A file or folder the launcher found. Its icon is that of `found:<id>`. */
export interface FoundFile {
  id: number;
  name: string;
  /** Where it is. */
  folder: string;
  isFolder: boolean;
}

export interface FilePreview {
  file: FoundFile;
  size: number | null;
  /** Milliseconds since 1970. */
  modified: number | null;
  /** The beginning of a file that is nothing but text. */
  text: string | null;
  /** What is in a folder; those ending in a backslash are folders themselves. */
  entries: string[] | null;
}

/** A window in the switcher, the active one first. */
export interface OpenWindow {
  handle: number;
  title: string;
  appId: string;
  appName: string;
  minimized: boolean;
  active: boolean;
}

export interface LauncherState {
  apps: LauncherApp[];
  /** Identifiers, latest first. */
  recent: string[];
  userName: string;
  /** False while another program holds the global shortcut. */
  shortcutReady: boolean;
  clipboardShortcutReady: boolean;
  /** These are true while they are not set, too. */
  hubShortcutReady: boolean;
  switcherShortcutReady: boolean;
  previewShortcutReady: boolean;
}

export type ShortcutsReady = Pick<LauncherState, Extract<keyof LauncherState, `${string}Ready`>>;

export interface Metrics {
  /** Percent of all processors together. */
  cpu: number;
  memory: number;
  /** Bytes. */
  memoryUsed: number;
  memoryTotal: number;
}

export interface Network {
  kind: "wifi" | "ethernet" | "cellular" | "other";
  name: string;
  /** False when connected to a network that leads nowhere. */
  internet: boolean;
  /** Bars from 0 to 5, for radios. */
  signal: number | null;
}

/** How the user likes dates, times and temperatures written. */
export interface ClockFormat {
  locale: string;
  hour24: boolean;
  /** Its system of measurement is the one of the United States. */
  fahrenheit: boolean;
}

/** Somewhere to show the weather for. */
export interface WeatherPlace {
  name: string;
  /** What tells it from others of that name, such as `England, United Kingdom`. */
  area: string;
  latitude: number;
  longitude: number;
}

/** In Celsius, kilometres per hour, percent and seconds since 1970. */
export interface Forecast {
  /** Seconds to add to a time to get the clock at the place. */
  utcOffset: number;
  /** Such as `Europe/London`. Unlike the offset, it knows when the clocks change. */
  timeZone: string | null;
  temperature: number;
  feelsLike: number | null;
  humidity: number | null;
  wind: number | null;
  /** A weather code of the World Meteorological Organization. */
  code: number;
  /** The sun is up. */
  day: boolean;
  hours: ForecastHour[];
  days: ForecastDay[];
}

export interface ForecastHour {
  at: number;
  temperature: number;
  code: number;
  day: boolean;
  /** The chance of rain or snow. */
  rain: number | null;
}

export interface ForecastDay {
  /** When it begins at the place. */
  at: number;
  high: number;
  low: number;
  code: number;
  rain: number | null;
}

/** Times are in milliseconds since 1970. */
export interface WeatherView {
  /** The last one that arrived, however old it is. */
  forecast: Forecast | null;
  updatedAt: number;
  /** Why there is nothing newer, in words for the user. */
  problem: string | null;
  /** When it is worth asking again. */
  nextAt: number;
}

export interface SystemState {
  /** `null` when offline. */
  network: Network | null;
  /** `null` on computers without one. */
  battery: Battery | null;
  region: ClockFormat;
}

export type SystemPage =
  | "about"
  | "accessibility"
  | "account"
  | "apps"
  | "battery"
  | "bluetooth"
  | "camera"
  /** The list of screens and speakers Windows can play to. */
  | "cast"
  | "colorFilters"
  | "colors"
  | "dateTime"
  | "defaultApps"
  | "display"
  | "documents"
  | "downloads"
  | "hotspot"
  | "keyboard"
  | "language"
  | "location"
  | "microphone"
  | "mixer"
  | "mouse"
  | "music"
  | "nearbySharing"
  | "network"
  | "nightLight"
  | "notifications"
  | "notificationAccess"
  | "notificationSettings"
  | "pictures"
  | "printers"
  | "privacy"
  | "quickSettings"
  | "sound"
  | "startupApps"
  | "storage"
  | "taskManager"
  | "update"
  | "vpn"
  | "wallpaper"
  | "wifi";

/** Somewhere sound can go. */
export interface Output {
  id: string;
  name: string;
  current: boolean;
}

/** A program that makes sound, or did a moment ago. */
export interface MixerApp {
  /** `system` for the sounds of Windows itself. */
  id: string;
  name: string;
  /** Percent of the volume of the computer. */
  level: number;
  muted: boolean;
  active: boolean;
}

export interface Mixer {
  outputs: Output[];
  apps: MixerApp[];
}

export interface WifiNetwork {
  name: string;
  /** From 0 to 5. */
  bars: number;
  /** It needs a password. */
  secure: boolean;
  /** Windows can join it without asking for anything. */
  known: boolean;
  connected: boolean;
}

/** Whether each is on; `null` for ones the computer does not have. */
export interface Radios {
  wifi: boolean | null;
  bluetooth: boolean | null;
}

export interface BatteryDetails {
  charging: boolean;
  /** Windows is saving energy. */
  saver: boolean;
  /** `null` until Windows can tell, and while plugged in. */
  secondsLeft: number | null;
}

/** A program that keeps an icon in the notification area. */
export interface TrayApp {
  id: string;
  name: string;
  /** What the program says when the mouse rests on its icon. */
  tip: string;
  /** The id of its picture, which changes when the picture does. */
  icon: string;
  running: boolean;
  /** Clicks reach the program, which then shows its own menu. */
  live: boolean;
}

export type TrayClick = "left" | "double" | "right";

export type ScreenTimeKeep = "twoWeeks" | "threeMonths" | "oneYear" | "twoYears";

/** Days since 1 January 1970 by the user's own calendar, both included. */
export type DaySpan = [from: number, to: number];

/** Times are in milliseconds. */
export interface ScreenTime {
  today: number;
  /** Minutes since midnight. */
  minute: number;
  /** The first day of all that are kept. */
  first: number | null;
  /** Only those on which something was counted. */
  days: { day: number; time: number; app: string | null }[];
  /** By the hour, of a single day only; `app` is the one used most. */
  hours: { time: number; app: string | null }[];
  hoursBefore: number[];
  /** The most used first. */
  apps: AppTime[];
  /** One for each span that was asked about. */
  totals: number[];
  /** Some of it could not be read. */
  incomplete: boolean;
}

export interface AppTime {
  id: string;
  name: string;
  front: number;
  /** Running while something else was in front. */
  behind: number;
}

/** Rates are in bytes each second, shares in percent of the whole computer. */
export interface Activity {
  processor: number;
  memoryUsed: number;
  memoryTotal: number;
  disk: number | null;
  received: number | null;
  sent: number | null;
  graphics: number | null;
  /** Degrees Celsius, from the few drivers that tell. */
  graphicsHeat: number | null;
  /** `null` without an AI processor. */
  neural: number | null;
  programs: Program[];
  /** Changes when a drive comes or goes. */
  drives: number;
}

/** All processes that run from files of the same name. */
export interface Program {
  id: string;
  name: string;
  /** The id of its icon; `null` when it has none. */
  icon: string | null;
  processes: number;
  processor: number;
  memory: number;
  transferred: number;
  canEnd: boolean;
}

export interface Drive {
  letter: string;
  kind: "fixed" | "removable" | "network";
  name: string;
  /** In bytes; `null` while it does not answer. */
  space: [free: number, total: number] | null;
}

/** What a chosen backup holds, in words for the user. */
export interface ChosenBackup {
  file: string;
  parts: string[];
}

/** A program that plays something, or could go on to. */
export interface MediaSource {
  key: number;
  name: string;
  /** The application whose icon to show, if it is known. */
  app: string | null;
  playing: boolean;
  /** The one the player shows. */
  current: boolean;
}

export interface LyricsLine {
  /** Milliseconds from the beginning. */
  at: number;
  /** Empty while nobody sings. */
  text: string;
}

export interface Lyrics {
  /** What they belong to, as it may have changed meanwhile. */
  title: string;
  artist: string;
  /** Empty when there are none with times. */
  lines: LyricsLine[];
}

export interface Note {
  /** When it was begun, in milliseconds since 1970. */
  id: number;
  text: string;
  changedAt: number;
}

export interface Notes {
  /** The last written in first. */
  notes: Note[];
  /** Something the user should know about them. */
  problem: string | null;
}

export type AssistantId =
  | "chatGpt"
  | "claude"
  | "gemini"
  | "copilot"
  | "perplexity"
  | "grok"
  | "deepSeek"
  | "mistral"
  | "notebookLm"
  | "poe"
  | "qwen"
  | "kimi"
  | "metaAi"
  | "huggingFace";

/** A calendar the user follows. Its link stays in the backend. */
export interface CalendarFeed {
  id: number;
  name: string;
  /** An index into the colours of `utils/events.ts`. */
  colour: number;
  /** Where it comes from, such as `calendar.google.com`. */
  site: string;
  events: number;
  /** Milliseconds since 1970; zero until it was read. */
  updatedAt: number;
  problem: string | null;
}

export interface CalendarFeeds {
  calendars: CalendarFeed[];
  problem: string | null;
}

/** Times are in minutes since 1970 on the user's own clock. */
export interface CalendarEvent {
  title: string;
  start: number;
  end: number;
  allDay: boolean;
  calendar: string;
  colour: number;
}

/** What begins within ten minutes. */
export interface SoonEvent {
  title: string;
  start: number;
  colour: number;
  /** How many others begin soon as well. */
  more: number;
}

/** What files were dropped on. Anywhere else is the shelf. */
export type Landing = { kind: "shelf" } | { kind: "bin" } | { kind: "app"; id: string };

export interface KeyboardLayout {
  id: number;
  /** Such as "English (United States)". */
  name: string;
  /** Such as "ENG". */
  code: string;
}

export interface Language {
  /** The layout in use. Not always among the others. */
  current: number;
  layouts: KeyboardLayout[];
}

/** Bytes in a second. */
export interface NetworkSpeed {
  down: number;
  up: number;
}

export interface JumpItem {
  name: string;
  /** The same for the same picture; `null` without one. */
  icon: string | null;
}

/** A part of what Windows shows in the menu of an application. */
export interface JumpSection {
  /** Empty when the application gave it none. */
  title: string;
  items: JumpItem[];
}

/** Something small that just happened, for the Dynamic Island. */
export type News =
  | { kind: "capsLock"; on: boolean }
  | { kind: "brightness"; level: number }
  | ({ kind: "bluetooth" } & DeviceNews)
  | ({ kind: "wifi" } & NetworkNews);

export interface DeviceNews {
  name: string;
  connected: boolean;
  /** Percent, from those that tell. */
  battery: number | null;
}

export interface NetworkNews {
  name: string;
  connected: boolean;
}

export type ControlSwitch =
  | "wifi"
  | "bluetooth"
  | "airplane"
  | "nightLight"
  | "doNotDisturb"
  | "darkMode"
  | "energySaver"
  | "hotspot"
  | "nearbySharing";

/** Whether each is on; `null` for what this computer does not have. */
export type ControlSwitches = Record<ControlSwitch, boolean | null> & {
  /** Dark mode can also be chosen for one of these alone. */
  onlyDark: "apps" | "taskbar" | null;
};

/** A screen whose brightness can be changed. */
export interface ScreenLevel {
  /** `built-in` for the one that is part of the computer. */
  id: string;
  name: string;
  level: number;
}

export interface BluetoothDevice {
  address: string;
  name: string;
  connected: boolean;
  /** Headphones or a speaker, which can be connected from here. */
  audio: boolean;
  /** Percent, from those that tell. */
  battery: number | null;
}

export type Aid =
  | "magnifier"
  | "narrator"
  | "liveCaptions"
  | "voiceAccess"
  | "colorFilters"
  | "monoAudio"
  | "stickyKeys";

/** Whether each is on; `null` for what this version of Windows does not have. */
export type Aids = Record<Aid, boolean | null>;

/** How several screens are used together. */
export type Projection = "first" | "duplicate" | "extend" | "second";

export interface Projecting {
  current: Projection | null;
  /** How many are connected. */
  screens: number;
}
/** `today` is Bing's picture of the day, `photos` come from Unsplash through Picsum. */
export type WallpaperSection = "calm" | "nature" | "space" | "city" | "minimal" | "anime" | "today" | "photos";

export interface Wallpaper {
  id: string;
  /** `null` for the user's own. */
  service: "bing" | "wallhaven" | "picsum" | null;
  title: string;
  /** What it shows, or where. */
  about: string;
  author: string;
  /** Where the service shows it. */
  page: string;
  /** Where it comes from, when the service knows. */
  original: string;
  width: number;
  height: number;
  /** To show until the picture is there. */
  color: string | null;
}

export interface WallpaperDisplay {
  id: string;
  number: number;
  width: number;
  height: number;
  /** The id of our picture on it; `null` for the user's own. */
  picture: string | null;
}

export interface WallpapersView {
  displays: WallpaperDisplay[];
  recent: Wallpaper[];
  /** There is a wallpaper from before to go back to. */
  original: boolean;
  /** Windows changes the wallpaper by itself. */
  slideshow: boolean;
}

export type WallpaperSource =
  | { kind: "picture"; id: string; large: boolean }
  /** What a display shows now. */
  | { kind: "desktop"; display: string }
  /** The user's own, from before. */
  | { kind: "original" };

export type FileKind = "picture" | "sound" | "video" | "document" | "pdf" | "sheet" | "slides";

export type FileFormat =
  | "png"
  | "jpg"
  | "pdf"
  | "bmp"
  | "tiff"
  | "mp4"
  /** 720 lines at most. */
  | "mp4Small"
  | "mp3"
  | "m4a"
  | "wav"
  | "flac"
  | "docx"
  | "rtf"
  | "txt"
  | "xlsx"
  | "csv"
  | "pptx";

/** What is being converted, or was. */
export interface Converting {
  chosen: {
    kind: FileKind;
    names: string[];
    /** Empty when a document needs an office program that is not there. */
    offers: FileFormat[];
    /** Others that were chosen with them, and cannot be converted together. */
    leftOut: number;
  } | null;
  /** In percent. */
  running: { to: FileFormat; progress: number } | null;
  outcome: {
    made: string[];
    /** The folder they are in. */
    folder: string;
    failed: string[];
    why: string | null;
    stopped: boolean;
  } | null;
}

/** A picture in Windows' Screenshots folder. */
export interface Shot {
  name: string;
  /** Milliseconds since 1970. */
  at: number;
}

export type ShotAction = "open" | "copy" | "showInFolder" | "putOnShelf";
