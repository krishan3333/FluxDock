import { create } from "zustand";
import { on } from "../services/dock";
import { system } from "../services/system";
import type { DeviceNews, NetworkNews, News } from "../types/ipc";
import { glance } from "./islandStore";

/** Reports that arrive this soon after a local change may already be stale. */
const SETTLE_MS = 600;

/** What the island's small news is about. */
interface NewsStore {
  capsLock: boolean;
  brightness: number;
  /** The device that connected last, and the one that left last. */
  device: DeviceNews | null;
  goneDevice: DeviceNews | null;
  network: NetworkNews | null;
  setBrightness: (level: number) => void;
}

let changedAt = -SETTLE_MS;
let waiting: number | null = null;
let sending = false;

/** One at a time, because Windows needs a moment for each; the last one arrives. */
async function sendBrightness(level: number) {
  waiting = level;
  if (sending) return;
  sending = true;
  while (waiting !== null) {
    const next = waiting;
    waiting = null;
    await system.setBrightness(next).catch((error: unknown) => console.error("The brightness did not change", error));
  }
  sending = false;
}

export const useNewsStore = create<NewsStore>()((set) => ({
  capsLock: false,
  brightness: 0,
  device: null,
  goneDevice: null,
  network: null,
  setBrightness: (level) => {
    changedAt = performance.now();
    set({ brightness: level });
    glance("brightness"); // It stays while it is used.
    void sendBrightness(level);
  },
}));

const { setState } = useNewsStore;

function show(news: News) {
  switch (news.kind) {
    case "capsLock":
      setState({ capsLock: news.on });
      return glance("capsLock");
    case "brightness":
      if (performance.now() - changedAt < SETTLE_MS) return;
      setState({ brightness: news.level });
      return glance("brightness");
    case "bluetooth":
      setState(news.connected ? { device: news } : { goneDevice: news });
      return glance(news.connected ? "bluetooth" : "bluetoothGone");
    case "wifi":
      setState({ network: news });
      return glance("wifi");
  }
}

export async function connectNews(): Promise<void> {
  await on("island:news", show);
}
