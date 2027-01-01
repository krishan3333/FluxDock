import { ArrowDown, ArrowUp, Mic, MicOff } from "lucide-react";
import { gauges } from "../../services/gauges";
import { chooseLanguage, useGaugeStore } from "../../stores/gaugeStore";
import { useIslandStore } from "../../stores/islandStore";
import { currentLayout, formatSpeed, otherLayout } from "../../utils/gauges";
import type { WidgetItem } from "./WidgetCapsule";

export const SPEED_WIDTH = 78;
export const MICROPHONE_WIDTH = 36;
export const LANGUAGE_WIDTH = 46;

export function useSpeedItem(): WidgetItem[] {
  const { down, up } = useGaugeStore((state) => state.speed);
  const row = (Icon: typeof ArrowDown, bytes: number) => (
    <span className="flex items-center gap-1">
      <Icon size={11} strokeWidth={2.25} className={bytes >= 1024 ? "text-accent" : "text-ink-muted"} />
      <span className="flex-1 text-right">{formatSpeed(bytes)}</span>
    </span>
  );
  return [
    {
      key: "speed",
      width: SPEED_WIDTH,
      card: "network",
      description: `Download ${formatSpeed(down)}, upload ${formatSpeed(up)}`,
      content: (
        <span className="flex w-full flex-col px-1.5 text-[11px] leading-[15px] whitespace-nowrap tabular-nums">
          {row(ArrowDown, down)}
          {row(ArrowUp, up)}
        </span>
      ),
    },
  ];
}

export function useMicrophoneItem(): WidgetItem[] {
  const muted = useIslandStore((state) => state.microphoneMuted);
  const used = useIslandStore((state) => (state.inUse?.microphone.length ?? 0) > 0);
  if (muted === null) return [];
  const Icon = muted ? MicOff : Mic;
  return [
    {
      key: "microphone",
      width: MICROPHONE_WIDTH,
      onClick: () =>
        void gauges.setMicrophoneMuted(!muted).catch((error: unknown) => {
          console.error("Could not change the microphone", error);
        }),
      description: muted
        ? "Microphone is muted. Click to turn it on"
        : `Microphone is ${used ? "in use" : "on"}. Click to mute it`,
      content: (
        <Icon size={17} strokeWidth={1.75} className={muted ? "text-warning" : used ? "text-accent" : ""} />
      ),
    },
  ];
}

/** Nothing to show with only one language. */
export function useLanguageItem(): WidgetItem[] {
  const language = useGaugeStore((state) => state.language);
  const layout = currentLayout(language);
  if (!layout || language.layouts.length < 2) return [];
  const other = otherLayout(language);
  return [
    {
      key: "language",
      width: LANGUAGE_WIDTH,
      description: other ? `${layout.name}. Click for ${other.name}` : layout.name,
      content: <span className="text-[12px] font-semibold tracking-wide">{layout.code}</span>,
      ...(other ? { onClick: () => chooseLanguage(other.id) } : { card: "language" as const }),
    },
  ];
}
