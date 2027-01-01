import { describe, expect, it } from "vitest";
import type { BluetoothDevice } from "../types/ipc";
import { availableFirst, bluetoothDetail, darkModeDetail, describeDevice, mainDevice } from "./controls";

const device = (name: string, connected: boolean, audio = false, battery: number | null = null): BluetoothDevice => ({
  address: name,
  name,
  connected,
  audio,
  battery,
});

describe("controls", () => {
  it("puts what the computer lacks last and keeps the order otherwise", () => {
    const items = ["a", "b", "c", "d"].map((name) => ({ name, available: name !== "b" }));
    expect(availableFirst(items).map(({ name }) => name)).toEqual(["a", "c", "d", "b"]);
  });

  it("names connected headphones before a mouse", () => {
    const devices = [device("Mouse", true), device("Buds", true, true, 80), device("Speaker", false, true)];
    expect(mainDevice(devices)?.name).toBe("Buds");
    expect(bluetoothDetail(true, devices)).toBe("80% · Buds");
    expect(bluetoothDetail(true, devices.slice(0, 1))).toBe("Mouse");
    expect(bluetoothDetail(true, devices.slice(2))).toBeUndefined();
    expect(bluetoothDetail(false, devices)).toBeUndefined();
  });

  it("says how a device can be connected", () => {
    expect(describeDevice(device("Buds", true, true, 80))).toBe("Connected · 80% battery");
    expect(describeDevice(device("Buds", false, true))).toBe("Not connected");
    expect(describeDevice(device("Mouse", false))).toMatch(/by itself/);
  });

  it("tells when only a part is dark", () => {
    expect(darkModeDetail({ onlyDark: "apps" })).toBe("Only in apps");
    expect(darkModeDetail({ onlyDark: null })).toBeUndefined();
  });
});
