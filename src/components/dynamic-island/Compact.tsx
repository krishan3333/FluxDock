import { BellOff, BellRing, CalendarClock, Camera, Coffee, Mic, MicOff, Pause, Play } from "lucide-react";
import type { ReactNode } from "react";
import { useCountdown } from "../../hooks/useCountdown";
import { useOnScreen } from "../../hooks/useAutoHide";
import { useClock } from "../../hooks/useClock";
import { useDockStore } from "../../stores/dockStore";
import { dismissEvent, useIslandStore } from "../../stores/islandStore";
import { useCurrentLine, useLyrics } from "../../stores/lyricsStore";
import { useSystemStore } from "../../stores/systemStore";
import { colourOf, describeSoon } from "../../utils/events";
import type { LyricsLine } from "../../types/ipc";
import { describeNotice, describeUse, type IslandMode, timerIsActive } from "../../utils/island";
import { IconButton } from "../common/IconButton";
import { Slider } from "../common/Slider";
import { Artwork } from "./Artwork";
import { Cover } from "./Cover";
import { batteryIcon, volumeIcon } from "./icons";
import { BluetoothGoneView, BluetoothView, BrightnessView, CapsLockView, WifiView } from "./NewsViews";
import { NoticeImage, NoticeText } from "./Notices";
import { Reminder, useReminderLabel } from "./Reminder";
import { TimerRing } from "./TimerRing";
import { Visualizer } from "./Visualizer";

export type CompactMode = Exclude<IslandMode, "expanded">;

const VIEWS: Record<CompactMode, () => ReactNode> = {
  idle: IdleView,
  volume: VolumeView,
  brightness: BrightnessView,
  capsLock: CapsLockView,
  bluetooth: BluetoothView,
  bluetoothGone: BluetoothGoneView,
  wifi: WifiView,
  inUse: InUseView,
  microphone: MicrophoneView,
  battery: BatteryView,
  event: EventView,
  notifications: NoticeView,
  reminder: ReminderView,
  finished: FinishedView,
  media: MediaView,
  timer: TimerView,
};

export function Compact({ mode }: { mode: CompactMode }) {
  const View = VIEWS[mode];
  return <View />;
}

/**
 * A pill that is one large button. Controls inside it opt back in to the
 * pointer, because buttons cannot be nested.
 */
export function Pill({ label, onClick, children }: { label: string; onClick?: () => void; children: ReactNode }) {
  const setExpanded = useIslandStore((state) => state.setExpanded);
  return (
    <>
      <button
        type="button"
        aria-label={label}
        aria-expanded={onClick ? undefined : false}
        className="absolute inset-0 rounded-(--capsule-radius) transition-colors duration-150 hover:bg-tint/5"
        onClick={onClick ?? (() => setExpanded(true))}
      />
      <div className="pointer-events-none relative flex size-full items-center justify-center gap-2.5 px-2.5">
        {children}
      </div>
    </>
  );
}

function IdleView() {
  const volume = useIslandStore((state) => state.volume);
  const microphoneMuted = useIslandStore((state) => state.microphoneMuted);
  const awake = useIslandStore((state) => state.awake);
  const Icon = volumeIcon(volume ?? { level: 0, muted: false });
  return (
    <Pill label={`${volume ? `Controls, volume ${volume.level} percent` : "Controls"}${awake ? ", keeping the computer awake" : ""}`}>
      <Icon size={17} strokeWidth={1.75} className="text-ink-muted shrink-0" />
      {volume && <span className="w-6 tabular-nums">{volume.level}</span>}
      {microphoneMuted && <MicOff size={15} strokeWidth={1.75} className="text-ink-muted shrink-0" />}
      {awake && <Coffee size={15} strokeWidth={1.75} className="text-accent shrink-0" />}
    </Pill>
  );
}

function VolumeView() {
  const volume = useIslandStore((state) => state.volume);
  const setVolume = useIslandStore((state) => state.setVolume);
  const setMuted = useIslandStore((state) => state.setMuted);
  if (!volume) return null;
  return (
    <Pill label="More controls">
      <IconButton
        icon={volumeIcon(volume)}
        label={volume.muted ? "Unmute" : "Mute"}
        onClick={() => setMuted(!volume.muted)}
      />
      <div className="pointer-events-auto flex flex-1">
        <Slider label="Volume" value={volume.level} dimmed={volume.muted} onChange={setVolume} />
      </div>
      <span className="w-7 pr-1 text-right tabular-nums">{volume.level}</span>
    </Pill>
  );
}

function MicrophoneView() {
  const muted = useIslandStore((state) => state.microphoneMuted);
  const Icon = muted ? MicOff : Mic;
  return (
    <Pill label={muted ? "Microphone muted" : "Microphone on"}>
      <Icon size={17} strokeWidth={1.75} className={muted ? "text-warning" : "text-accent"} />
      <span>{muted ? "Microphone muted" : "Microphone on"}</span>
    </Pill>
  );
}

function InUseView() {
  const inUse = useIslandStore((state) => state.inUse);
  const text = describeUse(inUse);
  if (!text) return null;
  const Icon = inUse.camera.length ? Camera : Mic;
  return (
    <Pill label={text}>
      <Icon size={17} strokeWidth={1.75} className="text-running shrink-0" />
      <span className="truncate">{text}</span>
    </Pill>
  );
}

function BatteryView() {
  const battery = useIslandStore((state) => state.battery);
  if (!battery) return null;
  const Icon = batteryIcon(battery);
  const low = !battery.pluggedIn && battery.percent <= 20;
  const text = battery.pluggedIn ? "Plugged in" : low ? "Battery low" : "On battery";
  return (
    <Pill label={`${text}, ${battery.percent} percent`}>
      <Icon size={20} strokeWidth={1.75} className={low ? "text-warning" : "text-accent"} />
      <span>{text}</span>
      <span className="text-ink-muted tabular-nums">{battery.percent}%</span>
    </Pill>
  );
}

function NoticeView() {
  const notice = useIslandStore((state) => state.notices[0]);
  const unopened = useIslandStore((state) => state.unopened);
  const openNotice = useIslandStore((state) => state.openNotice);
  if (unopened !== null) {
    const text = `Could not open ${unopened}`;
    return (
      <Pill label={text}>
        <BellOff size={17} strokeWidth={1.75} className="text-warning shrink-0" />
        <span className="truncate">{text}</span>
      </Pill>
    );
  }
  if (!notice) return null;
  return (
    <Pill label={describeNotice(notice)} onClick={() => openNotice(notice)}>
      <NoticeImage notice={notice} size={28} />
      <NoticeText notice={notice} />
    </Pill>
  );
}

/** A click opens the calendar it is in. */
function EventView() {
  const soon = useIslandStore((state) => state.soon);
  const region = useSystemStore((state) => state.region);
  const now = useClock();
  if (!soon) return null;
  const about = [describeSoon(soon.start, now, region), soon.more > 0 && `${soon.more} more`].filter(Boolean).join(" · ");
  const open = () => {
    dismissEvent();
    const clock = document.querySelector('[data-widget="clock"]')?.getBoundingClientRect();
    const anchor = clock ? clock.left + clock.width / 2 : window.innerWidth / 2;
    useDockStore.getState().openMenu({ kind: "card", card: "clock", anchor });
  };
  return (
    <Pill label={`${soon.title}, ${about}. Open the calendar`} onClick={open}>
      <CalendarClock size={18} strokeWidth={1.75} className="shrink-0" style={{ color: colourOf(soon.colour) }} />
      <div role="alert" className="min-w-0 flex-1">
        <div className="truncate">{soon.title}</div>
        <div className="text-ink-muted truncate text-[11px] tabular-nums">{about}</div>
      </div>
    </Pill>
  );
}

function ReminderView() {
  return (
    <Pill label={useReminderLabel()}>
      <Reminder lines={1} />
    </Pill>
  );
}

function FinishedView() {
  const controlTimer = useIslandStore((state) => state.controlTimer);
  return (
    <Pill label="Time is up. Dismiss" onClick={() => controlTimer({ kind: "reset" })}>
      <BellRing size={17} strokeWidth={1.75} className="text-accent" />
      <span>Time is up</span>
    </Pill>
  );
}

function MediaView() {
  const media = useIslandStore((state) => state.media);
  const hasTimer = useIslandStore((state) => timerIsActive(state.timer));
  const controlMedia = useIslandStore((state) => state.controlMedia);
  if (!media) return null;
  const title = media.title || "Unknown title";
  return (
    <Pill label={`${title}${media.artist ? `, ${media.artist}` : ""}`}>
      <Artwork size={36} radius={12} />
      <div className="min-w-0 flex-1">
        <div className="truncate">{title}</div>
        <Cover>
          <UnderTitle artist={media.artist} />
        </Cover>
      </div>
      {hasTimer && <Countdown size={22} />}
      {/* The level gives way to a button when the pointer is on the island. */}
      <div className="grid size-8 shrink-0 place-items-center">
        <div className="col-start-1 row-start-1 transition-opacity duration-150 group-hover/island:opacity-0">
          <Cover>
            <Visualizer playing={media.playing} />
          </Cover>
        </div>
        <div className="col-start-1 row-start-1 opacity-0 transition-opacity duration-150 group-hover/island:opacity-100 focus-within:opacity-100">
          <IconButton
            icon={media.playing ? Pause : Play}
            label={media.playing ? "Pause" : "Play"}
            filled
            size={15}
            disabled={!media.canToggle}
            onClick={() => controlMedia("toggle")}
          />
        </div>
      </div>
    </Pill>
  );
}

/** The artist, or what they sing right now if the user wants to read along. */
function UnderTitle({ artist }: { artist: string }) {
  const wanted = useDockStore(({ preferences }) => preferences.lyrics && preferences.lyricsOnIsland);
  const onScreen = useOnScreen();
  const { lines } = useLyrics(wanted && onScreen);
  const line = useCurrentLine(wanted ? lines : NO_LINES);
  const sung = wanted && lines[line]?.text;
  if (!sung) return artist && <div className="text-ink-muted truncate text-[11px]">{artist}</div>;
  return (
    <div key={line} className="tile-enter text-accent truncate text-[11px]">
      {sung}
    </div>
  );
}

const NO_LINES: LyricsLine[] = [];

function TimerView() {
  return (
    <Pill label="Focus timer">
      <Countdown size={26} />
    </Pill>
  );
}

function Countdown({ size }: { size: number }) {
  const { phase, text, left } = useCountdown();
  return (
    <div className="flex shrink-0 items-center gap-2">
      <TimerRing size={size} left={left} paused={phase === "paused"} />
      <span className={`tabular-nums ${phase === "paused" ? "text-ink-muted" : ""}`}>{text}</span>
    </div>
  );
}
