import { invoke } from "@tauri-apps/api/core";
import type { BatteryDetails, Mixer, Radios, SystemState, TrayApp, TrayClick, WifiNetwork } from "../types/ipc";

/** Typed wrappers around the system widgets' commands. */
export const system = {
  state: () => invoke<SystemState>("system_state"),
  /** Turns `system:metrics` events on or off. */
  setMonitoring: (on: boolean) => invoke<void>("set_monitoring", { on }),
  refreshNetwork: () => invoke<void>("refresh_network"),
  /** `null` when Windows does not let programs see them. */
  wifiNetworks: (scan: boolean) => invoke<WifiNetwork[] | null>("wifi_networks", { scan }),
  connectWifi: (name: string) => invoke<void>("connect_wifi", { name }),
  radios: () => invoke<Radios>("radios"),
  switchRadio: (name: keyof Radios, on: boolean) => invoke<void>("switch_radio", { name, on }),
  battery: () => invoke<BatteryDetails | null>("battery_details"),
  mixer: () => invoke<Mixer>("mixer"),
  setAppVolume: (id: string, level: number) => invoke<void>("set_app_volume", { id, level }),
  setAppMuted: (id: string, muted: boolean) => invoke<void>("set_app_muted", { id, muted }),
  setOutput: (id: string) => invoke<void>("set_output", { id }),
  /** `null` when the screen has none that programs can change. */
  brightness: () => invoke<number | null>("brightness"),
  setBrightness: (level: number) => invoke<void>("set_brightness", { level }),
  trayApps: () => invoke<TrayApp[]>("tray_apps"),
  openTrayApp: (id: string) => invoke<void>("open_tray_app", { id }),
  clickTrayIcon: (id: string, click: TrayClick) => invoke<void>("click_tray_icon", { id, click }),
  endTrayApp: (id: string) => invoke<void>("end_tray_app", { id }),
};
