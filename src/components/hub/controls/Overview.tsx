import {
  Accessibility,
  ArrowUpRight,
  BatteryPlus,
  BellMinus,
  Bluetooth,
  ChevronRight,
  Coffee,
  Contrast,
  type LucideIcon,
  MonitorSmartphone,
  MoonStar,
  Plane,
  RadioTower,
  Share2,
  Wifi,
} from "lucide-react";
import { useCallback, useState } from "react";
import { usePoll } from "../../../hooks/usePoll";
import { useSwitches } from "../../../hooks/useSwitches";
import { controls } from "../../../services/controls";
import { useIslandStore } from "../../../stores/islandStore";
import { useSystemStore } from "../../../stores/systemStore";
import type { BluetoothDevice, ControlSwitch, ControlSwitches, SystemPage } from "../../../types/ipc";
import { availableFirst, bluetoothDetail, darkModeDetail } from "../../../utils/controls";
import { openPage } from "../../cards/Card";
import { Problem, SwitchTile } from "../parts";
import { BrightnessTile } from "./BrightnessTile";
import type { SubPageName } from "./SubPage";
import { VolumeTile } from "./VolumeTile";

const DEVICES_INTERVAL = 6_000;

interface Control {
  name: ControlSwitch;
  title: string;
  icon: LucideIcon;
  /** More about it, here or in Windows. */
  opens?: SubPageName;
  page?: SystemPage;
}

const CONTROLS: readonly Control[] = [
  { name: "wifi", title: "Wi-Fi", icon: Wifi, opens: "wifi" },
  { name: "bluetooth", title: "Bluetooth", icon: Bluetooth, opens: "bluetooth" },
  { name: "doNotDisturb", title: "Do not disturb", icon: BellMinus },
  { name: "nightLight", title: "Night light", icon: MoonStar, page: "nightLight" },
  { name: "darkMode", title: "Dark mode", icon: Contrast },
  { name: "energySaver", title: "Energy saver", icon: BatteryPlus },
  { name: "airplane", title: "Airplane mode", icon: Plane },
  { name: "hotspot", title: "Mobile hotspot", icon: RadioTower, page: "hotspot" },
  { name: "nearbySharing", title: "Nearby sharing", icon: Share2, page: "nearbySharing" },
];

const memory: { last: ControlSwitches | null } = { last: null };

export function Overview({ onOpen }: { onOpen: (page: SubPageName) => void }) {
  const { values, problem, change } = useSwitches<ControlSwitch, ControlSwitches>({
    read: controls.switches,
    write: controls.setSwitch,
    memory,
  });
  const awake = useIslandStore((state) => state.awake);
  const keepAwake = useIslandStore((state) => state.keepAwake);
  const network = useSystemStore((state) => state.network);
  const devices = useDevices(values?.bluetooth ?? null);

  const detail: Partial<Record<ControlSwitch, string>> = {
    wifi: values?.wifi && network?.kind === "wifi" ? network.name : undefined,
    bluetooth: bluetoothDetail(values?.bluetooth ?? null, devices),
    darkMode: values ? darkModeDetail(values) : undefined,
  };
  const tiles = CONTROLS.map(({ name, title, icon, opens, page }) => {
    const available = !values || values[name] !== null;
    const tile = (
      <SwitchTile
        key={name}
        icon={icon}
        name={title}
        detail={available ? detail[name] : "Not available"}
        on={values?.[name] ?? false}
        disabled={!available}
        onChange={(on) => void (values && change(name, on))}
        onMore={available && (opens || page) ? () => (opens ? onOpen(opens) : openPage(page!)) : undefined}
        moreIcon={opens ? ChevronRight : ArrowUpRight}
        opens={opens}
      />
    );
    return { available, tile };
  });
  const others = [
    <SwitchTile key="awake" icon={Coffee} name="Keep awake" on={awake} onChange={keepAwake} />,
    <PageTile
      key="accessibility"
      icon={Accessibility}
      name="Accessibility"
      detail="See, hear and type"
      opens="accessibility"
      onOpen={onOpen}
    />,
    <PageTile
      key="screens"
      icon={MonitorSmartphone}
      name="Project"
      detail="Screens and casting"
      opens="screens"
      onOpen={onOpen}
    />,
  ].map((tile) => ({ available: true, tile }));

  return (
    <>
      <div className="mb-2.5 grid grid-cols-2 gap-2.5">
        <VolumeTile onMore={() => onOpen("sound")} />
        <BrightnessTile />
      </div>
      {problem && <Problem>{problem}</Problem>}
      <div className="grid grid-cols-3 gap-2.5">{availableFirst([...tiles, ...others]).map(({ tile }) => tile)}</div>
    </>
  );
}

/** The paired devices, while Bluetooth is on. */
function useDevices(on: boolean | null): BluetoothDevice[] {
  const [devices, setDevices] = useState<BluetoothDevice[]>([]);
  const look = useCallback(async () => {
    if (!on) return;
    try {
      setDevices(await controls.bluetoothDevices());
    } catch (error) {
      console.warn("No answer about Bluetooth devices", error);
    }
  }, [on]);
  // Starts over when Bluetooth is switched on.
  usePoll(look, on ? DEVICES_INTERVAL : DEVICES_INTERVAL - 1);
  return devices;
}

interface PageTileProps {
  icon: LucideIcon;
  name: string;
  detail: string;
  opens: SubPageName;
  onOpen: (page: SubPageName) => void;
}

/** Looks like a switch, but leads on to more of them. */
function PageTile({ icon: Icon, name, detail, opens, onOpen }: PageTileProps) {
  return (
    <div className="tile h-[68px]">
      <button
        type="button"
        data-opens={opens}
        className="flex size-full items-center gap-3 rounded-[16px] px-3 text-left transition duration-150 hover:bg-tint/5 active:scale-[0.98]"
        onClick={() => onOpen(opens)}
      >
        <span className="grid size-10 shrink-0 place-items-center rounded-full bg-tint/10">
          <Icon size={18} strokeWidth={1.9} />
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[13px] font-medium">{name}</span>
          <span className="text-ink-muted block truncate text-[11px]">{detail}</span>
        </span>
        <ChevronRight size={16} strokeWidth={1.9} className="text-ink-muted shrink-0" />
      </button>
    </div>
  );
}
