// Small news that is not about sound: keys, the screen, devices and networks.
import { ArrowBigUpDash, BluetoothConnected, BluetoothOff, Sun, SunDim, Wifi, WifiOff } from "lucide-react";
import { useNewsStore } from "../../stores/newsStore";
import type { DeviceNews } from "../../types/ipc";
import { Slider } from "../common/Slider";
import { Pill } from "./Compact";

export function BrightnessView() {
  const level = useNewsStore((state) => state.brightness);
  const setBrightness = useNewsStore((state) => state.setBrightness);
  const Icon = level < 50 ? SunDim : Sun;
  return (
    <Pill label={`Brightness ${level} percent. More controls`}>
      <span className="grid size-8 shrink-0 place-items-center">
        <Icon size={17} strokeWidth={1.75} />
      </span>
      <div className="pointer-events-auto flex flex-1">
        <Slider label="Brightness" value={level} onChange={setBrightness} />
      </div>
      <span className="w-7 pr-1 text-right tabular-nums">{level}</span>
    </Pill>
  );
}

export function CapsLockView() {
  const on = useNewsStore((state) => state.capsLock);
  return (
    <Pill label={`Caps Lock ${on ? "on" : "off"}`}>
      <ArrowBigUpDash
        size={19}
        strokeWidth={1.75}
        fill={on ? "currentColor" : "none"}
        className={`shrink-0 ${on ? "text-accent" : "text-ink-muted"}`}
      />
      <span>Caps Lock</span>
      <span className={on ? "text-accent font-semibold" : "text-ink-muted"}>{on ? "On" : "Off"}</span>
    </Pill>
  );
}

function DeviceView({ device }: { device: DeviceNews | null }) {
  if (!device) return null;
  const { name, connected, battery } = device;
  const Icon = connected ? BluetoothConnected : BluetoothOff;
  const state = connected ? "Connected" : "Disconnected";
  return (
    <Pill label={`${name}, ${state}${battery === null ? "" : `, battery ${battery} percent`}`}>
      <span
        className={`grid size-8 shrink-0 place-items-center rounded-full ${connected ? "bg-accent/16 text-accent" : "text-ink-muted bg-tint/8"}`}
      >
        <Icon size={16} strokeWidth={1.9} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate">{name}</div>
        <div className="text-ink-muted truncate text-[11px]">{state}</div>
      </div>
      {battery !== null && <span className="shrink-0 pr-1.5 font-semibold tabular-nums">{battery}%</span>}
    </Pill>
  );
}

export function BluetoothView() {
  return <DeviceView device={useNewsStore((state) => state.device)} />;
}

export function BluetoothGoneView() {
  return <DeviceView device={useNewsStore((state) => state.goneDevice)} />;
}

export function WifiView() {
  const network = useNewsStore((state) => state.network);
  if (!network) return null;
  const { name, connected } = network;
  const Icon = connected ? Wifi : WifiOff;
  const state = connected ? "Connected" : "Disconnected";
  return (
    <Pill label={`${name}, ${state}`}>
      <span
        className={`grid size-8 shrink-0 place-items-center rounded-full ${connected ? "bg-accent/16 text-accent" : "text-ink-muted bg-tint/8"}`}
      >
        <Icon size={16} strokeWidth={1.9} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate">{name}</div>
        <div className="text-ink-muted truncate text-[11px]">{state}</div>
      </div>
    </Pill>
  );
}
