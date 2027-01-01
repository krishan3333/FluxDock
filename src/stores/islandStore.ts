import { create } from "zustand";
import { on } from "../services/dock";
import { island } from "../services/island";
import { useDockStore } from "./dockStore";
import type { Battery, FocusTimer, InUse, Media, MediaAction, Notice, Notices, SoonEvent, TimerAction, Volume } from "../types/ipc";
import { readCover } from "../utils/cover";
import { type Glance, newlyInUse } from "../utils/island";

const GLANCE_MS: Record<Glance, number> = {
  volume: 1800,
  brightness: 1800,
  capsLock: 1600,
  bluetooth: 4000,
  bluetoothGone: 3000,
  wifi: 3500,
  inUse: 4000,
  microphone: 2200,
  battery: 4500,
  event: 20_000,
  notifications: 6000,
};
/** How long news stays after the pointer leaves it. */
const RELEASE_MS = 900;
/** How long a paused song stays before the island comes to rest. */
const LISTENING_MS = 10_000;
/** Reports that arrive this soon after a local change may already be stale. */
const SETTLE_MS = 200;
/** A player that has not moved by then will not. */
const SEEK_MS = 2000;

interface IslandStore {
  volume: Volume | null;
  microphoneMuted: boolean | null;
  battery: Battery | null;
  inUse: InUse;
  /** The computer is kept from sleeping. */
  awake: boolean;
  media: Media | null;
  /** `performance.now()` when `media` was correct. */
  mediaAt: number;
  artwork: string | null;
  /** The colour that stands out in it. */
  artworkColour: string | null;
  /** Latest first; empty unless the user wants them. */
  notices: Notice[];
  /** The program of a notification that could not be opened. */
  unopened: string | null;
  /** An event that begins soon. */
  soon: SoonEvent | null;
  timer: FocusTimer;
  timerAt: number;
  glances: Glance[];
  listening: boolean;
  expanded: boolean;
  /** Whether the dock is on screen at all. */
  visible: boolean;
  setExpanded: (expanded: boolean) => void;
  setVolume: (level: number) => void;
  setMuted: (muted: boolean) => void;
  controlMedia: (action: MediaAction) => void;
  /** Goes on playing from there, in milliseconds. */
  seek: (positionMs: number) => void;
  controlTimer: (action: TimerAction) => void;
  keepAwake: (on: boolean) => void;
  openNotice: (notice: Notice) => void;
  clearNotices: () => void;
}

function report(action: Promise<void>) {
  action.catch((error: unknown) => console.error("Island action failed", error));
}

export const useIslandStore = create<IslandStore>()((set, get) => ({
  volume: null,
  microphoneMuted: null,
  battery: null,
  inUse: { microphone: [], camera: [] },
  awake: false,
  media: null,
  mediaAt: 0,
  artwork: null,
  artworkColour: null,
  notices: [],
  unopened: null,
  soon: null,
  timer: { phase: "idle", durationMs: 0, remainingMs: 0 },
  timerAt: 0,
  glances: [],
  listening: false,
  expanded: false,
  visible: true,

  setExpanded: (expanded) => {
    if (get().expanded === expanded) return;
    // A reminder is shown even then, but there is nothing behind it to open.
    if (expanded && !useDockStore.getState().preferences.island.enabled) return;
    // The controls already show what the news was about.
    if (expanded) dropGlances();
    set({ expanded });
    // They do not show what begins soon, so that waits until they are closed.
    if (!expanded && get().glances.includes("event")) expire("event", GLANCE_MS.event);
  },

  setVolume: (value) => {
    const { volume } = get();
    const level = Math.round(Math.max(0, Math.min(100, value)));
    if (!volume || (level === volume.level && !volume.muted)) return;
    applyLocally({ level, muted: volume.muted && level === 0 });
    sendVolume(level);
  },

  setMuted: (muted) => {
    const { volume } = get();
    if (!volume) return;
    applyLocally({ ...volume, muted });
    report(island.setMuted(muted));
  },

  controlMedia: (action) => report(island.controlMedia(action)),
  seek: (positionMs) => {
    const { media } = get();
    if (!media?.canSeek) return;
    const position = Math.round(Math.max(0, Math.min(media.durationMs ?? Infinity, positionMs)));
    set({ media: { ...media, positionMs: position }, mediaAt: performance.now() });
    clearTimeout(seeking);
    // It says nothing when it does not follow.
    seeking = setTimeout(() => void island.state().then(({ media }) => showMedia(media), () => {}), SEEK_MS);
    report(island.controlMedia({ seek: position }));
  },
  controlTimer: (action) => report(island.controlTimer(action)),
  keepAwake: (on) => report(island.keepAwake(on)),

  openNotice: (notice) => {
    dropGlance("notifications");
    get().setExpanded(false);
    island.openNotice(notice.id).catch((error: unknown) => {
      console.error("Could not open a notification", error);
      setState({ unopened: notice.name || "the app" });
      glance("notifications");
    });
  },
  clearNotices: () => report(island.clearNotices()),
}));

const { getState, setState } = useIslandStore;

// Volume: shown at once, sent at most once per frame, then confirmed.

let nextLevel: number | null = null;
let settling: ReturnType<typeof setTimeout> | undefined;
let reported: Volume | null = null;

function sendVolume(level: number) {
  if (nextLevel === null) {
    requestAnimationFrame(() => {
      if (nextLevel !== null) report(island.setVolume(nextLevel));
      nextLevel = null;
    });
  }
  nextLevel = level;
}

function applyLocally(volume: Volume) {
  clearTimeout(settling);
  settling = setTimeout(() => {
    settling = undefined;
    showVolume(reported);
  }, SETTLE_MS);
  showVolume(volume);
}

/** Its slider already shows the level, and must not move away from the pointer. */
function volumeCardOpen(): boolean {
  const { menu } = useDockStore.getState();
  return menu?.kind === "card" && menu.card === "volume";
}

function showVolume(volume: Volume | null) {
  const previous = getState().volume;
  if (volume?.level === previous?.level && volume?.muted === previous?.muted) return;
  setState({ volume });
  // A device appearing or disappearing is not a volume change.
  if (volume && previous) glance("volume");
}

// News: each kind times out by itself, and waits while the pointer is on it.

const timeouts = new Map<Glance, ReturnType<typeof setTimeout>>();
let held = false;
const muffled: Glance[] = [];

/** Keeps quiet about one kind until the returned function is called. */
export function muffle(kind: Glance): () => void {
  muffled.push(kind);
  dropGlance(kind);
  return () => void muffled.splice(muffled.indexOf(kind), 1);
}

function expire(kind: Glance, delay: number) {
  clearTimeout(timeouts.get(kind));
  timeouts.set(
    kind,
    setTimeout(() => {
      timeouts.delete(kind);
      setState(({ glances }) => ({ glances: glances.filter((other) => other !== kind) }));
    }, delay),
  );
}

function dropGlance(kind: Glance) {
  clearTimeout(timeouts.get(kind));
  timeouts.delete(kind);
  setState(({ glances }) => ({ glances: glances.filter((other) => other !== kind) }));
}

function dropGlances() {
  for (const timeout of timeouts.values()) clearTimeout(timeout);
  timeouts.clear();
  setState(({ glances }) => ({ glances: glances.filter((kind) => kind === "event") }));
}

export function glance(kind: Glance) {
  const { glances, expanded } = getState();
  if (muffled.includes(kind)) return;
  if (kind === "volume" && (expanded || volumeCardOpen())) return;
  if (!glances.includes(kind)) setState({ glances: [...glances, kind] });
  if (!held && !(expanded && kind === "event")) expire(kind, GLANCE_MS[kind]);
}

/** The user has seen it. */
export const dismissEvent = () => dropGlance("event");

export function holdGlances(hold: boolean) {
  if (held === hold) return;
  held = hold;
  const { glances, expanded } = getState();
  for (const kind of glances) {
    if (hold) clearTimeout(timeouts.get(kind));
    // The pointer may only have passed by, and nobody should miss an event.
    else if (kind !== "event") expire(kind, RELEASE_MS);
    else if (!expanded) expire(kind, GLANCE_MS.event);
  }
}

// Media

let seeking: ReturnType<typeof setTimeout> | undefined;
let listeningTimeout: ReturnType<typeof setTimeout> | undefined;

function showMedia(media: Media | null) {
  const { media: previous, listening } = getState();
  clearTimeout(listeningTimeout);
  clearTimeout(seeking);
  if (listening && !media?.playing) {
    listeningTimeout = setTimeout(() => setState({ listening: false }), LISTENING_MS);
  }
  setState({ media, mediaAt: performance.now(), listening: listening || !!media?.playing });
  if (media?.artwork !== previous?.artwork) void loadArtwork(media?.artwork ?? null);
}

async function loadArtwork(revision: number | null) {
  let url: string | null = null;
  let colour: string | null = null;
  if (revision !== null) {
    try {
      const bytes = await island.artwork();
      if (bytes.byteLength > 0) {
        const picture = new Blob([bytes]);
        url = URL.createObjectURL(picture);
        colour = await readCover(picture);
      }
    } catch (error) {
      console.warn("Could not load the artwork", error);
    }
  }
  const { media, artwork } = getState();
  if ((media?.artwork ?? null) !== revision) {
    if (url) URL.revokeObjectURL(url); // The track changed again meanwhile.
    return;
  }
  setState({ artwork: url, artworkColour: colour });
  if (artwork) URL.revokeObjectURL(artwork);
}

// Notifications

let noticesRevision = 0;

/** `null` until the preferences are known, when nothing is drawn yet either. */
function wantsNotices(): boolean | null {
  const { island: shows } = useDockStore.getState().preferences;
  return shows ? shows.enabled && shows.notifications : null;
}

/** Private text must be gone at once, whatever is still on its way. */
function followNoticesPreference() {
  let wanted = wantsNotices();
  useDockStore.subscribe(() => {
    const now = wantsNotices();
    if (now === wanted) return;
    wanted = now;
    if (now) return void loadNotices();
    setState({ notices: [], unopened: null });
    dropGlance("notifications");
  });
}

async function loadNotices() {
  try {
    showNotices(await island.notices());
  } catch (error) {
    console.error("Could not load the notifications", error);
  }
}

function showNotices({ notices, news, revision }: Notices) {
  if (revision < noticesRevision || wantsNotices() === false) return;
  noticesRevision = revision;
  const previous = getState().notices[0]?.id;
  setState({ notices });
  if (news && notices.length > 0) {
    setState({ unopened: null });
    // The list already shows it.
    if (!getState().expanded) glance("notifications");
  } else if (notices[0]?.id !== previous && getState().unopened === null) {
    dropGlance("notifications"); // It was about one that is gone.
  }
}

function showTimer(timer: FocusTimer) {
  setState({ timer, timerAt: performance.now() });
}

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectIsland(): Promise<void> {
  followNoticesPreference();
  await Promise.all([
    on("island:volume", (volume) => {
      reported = volume;
      if (settling === undefined) showVolume(volume);
    }),
    on("island:microphone", (microphoneMuted) => {
      const previous = getState().microphoneMuted;
      setState({ microphoneMuted });
      if (previous !== null && microphoneMuted !== null) glance("microphone");
    }),
    on("island:battery", (battery) => {
      setState({ battery });
      glance("battery");
    }),
    on("island:in-use", (inUse) => {
      const previous = getState().inUse;
      setState({ inUse });
      if (newlyInUse(inUse, previous)) glance("inUse");
      else if (inUse.microphone.length + inUse.camera.length === 0) {
        setState(({ glances }) => ({ glances: glances.filter((kind) => kind !== "inUse") }));
      }
    }),
    on("island:awake", (awake) => setState({ awake })),
    on("island:notifications", showNotices),
    on("island:media", showMedia),
    on("island:timer", showTimer),
    on("calendar:soon", (soon) => {
      setState({ soon });
      glance("event");
    }),
    on("dock:visibility", (visible) => setState({ visible })),
    on("dock:pressed-outside", () => getState().setExpanded(false)),
    on("dock:pointer-left", () => holdGlances(false)),
  ]);
  void loadNotices();
  const { volume, microphoneMuted, media, timer, inUse, awake } = await island.state();
  reported = volume;
  setState({ volume, microphoneMuted, inUse, awake });
  showMedia(media);
  showTimer(timer);
}
