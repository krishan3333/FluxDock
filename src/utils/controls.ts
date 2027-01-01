import type { BluetoothDevice, ControlSwitches } from "../types/ipc";

/** What the computer has comes first; otherwise the order stays. */
export function availableFirst<T extends { available: boolean }>(items: readonly T[]): T[] {
  return [...items.filter((item) => item.available), ...items.filter((item) => !item.available)];
}

/** Headphones before a mouse: theirs is the charge worth knowing. */
export function mainDevice(devices: readonly BluetoothDevice[]): BluetoothDevice | undefined {
  const connected = devices.filter((device) => device.connected);
  return connected.find((device) => device.audio) ?? connected[0];
}

/** Below the name of the Bluetooth switch; `undefined` leaves it at on or off. */
export function bluetoothDetail(on: boolean | null, devices: readonly BluetoothDevice[]): string | undefined {
  const device = on ? mainDevice(devices) : undefined;
  if (!device) return undefined;
  return device.battery === null ? device.name : `${device.battery}% · ${device.name}`;
}

export function describeDevice({ connected, audio, battery }: BluetoothDevice): string {
  if (connected) return battery === null ? "Connected" : `Connected · ${battery}% battery`;
  return audio ? "Not connected" : "Connects by itself when you use it";
}

export function darkModeDetail({ onlyDark }: Pick<ControlSwitches, "onlyDark">): string | undefined {
  if (onlyDark === "apps") return "Only in apps";
  return onlyDark === "taskbar" ? "Only the taskbar" : undefined;
}
