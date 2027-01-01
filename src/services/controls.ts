import { invoke } from "@tauri-apps/api/core";
import type {
  Aid,
  Aids,
  BluetoothDevice,
  ControlSwitch,
  ControlSwitches,
  Projecting,
  Projection,
  ScreenLevel,
} from "../types/ipc";

/** Typed wrappers around the commands of the hub's Controls page. */
export const controls = {
  switches: () => invoke<ControlSwitches>("switches"),
  /** Answers once it happened. */
  setSwitch: (name: ControlSwitch, on: boolean) => invoke<void>("set_switch", { name, on }),
  /** The screens whose brightness can be changed. Takes a moment. */
  screens: () => invoke<ScreenLevel[]>("screens"),
  setScreen: (id: string, level: number) => invoke<void>("set_screen", { id, level }),
  leaveWifi: () => invoke<void>("leave_wifi"),
  bluetoothDevices: () => invoke<BluetoothDevice[]>("bluetooth_devices"),
  /** Headphones and speakers only. Answers once the device did. */
  connectBluetooth: (address: string, on: boolean) => invoke<void>("connect_bluetooth", { address, on }),
  aids: () => invoke<Aids>("aids"),
  setAid: (name: Aid, on: boolean) => invoke<void>("set_aid", { name, on }),
  projecting: () => invoke<Projecting>("projecting"),
  setProjection: (projection: Projection) => invoke<void>("set_projection", { projection }),
};
