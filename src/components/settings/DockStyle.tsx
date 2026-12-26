import {
  Activity,
  AppWindow,
  Check,
  Columns2,
  Dock,
  Folder,
  GalleryHorizontal,
  LayoutGrid,
  Music,
  PanelBottom,
  SlidersHorizontal,
  Sparkles,
  Terminal,
  Volume1,
  Wifi,
} from "lucide-react";
import { useDockStore } from "../../stores/dockStore";
import { usePreferences } from "../../stores/settingsStore";
import type { DockPreferences } from "../../types/ipc";
import {
  indicatorWidth,
  matchingPreset,
  presetNames,
  presets,
  surface,
  type Preset,
} from "../../utils/appearance";
import { shapeOf } from "../../utils/shape";
import { AppImage } from "../common/AppImage";
import { Card, Row, Segmented, SwitchRow } from "./controls";

const symbols = {
  Classic: GalleryHorizontal,
  "Floating Icons": Sparkles,
  Glass: Dock,
  Minimal: AppWindow,
  Split: Columns2,
  "Edge to edge": PanelBottom,
} satisfies Record<Preset, typeof Dock>;

const samples = [
  { Icon: Folder, color: "#e8a129" },
  { Icon: Terminal, color: "#34354a" },
  { Icon: Music, color: "#e74d77" },
  { Icon: AppWindow, color: "#3278db" },
];

/** A sample row, without a second set of native hit targets or widget subscriptions. */
function Preview({ look }: { look: DockPreferences }) {
  const apps = useDockStore((state) => state.apps);
  const { height, icon, slot, margin } = shapeOf(look);
  const shared = look.dockLayout !== "capsules";
  return (
    <div
      className="style-preview relative flex h-32 items-end justify-center overflow-hidden"
      aria-hidden="true"
    >
      <svg
        viewBox="0 0 640 128"
        preserveAspectRatio="none"
        className="absolute inset-0 size-full fill-(--ridge)"
      >
        <circle cx="484" cy="49" r="13" fill="#fff3cf" />
        <path
          opacity=".35"
          d="M0 70 62 44 90 54 127 43 165 61 183 56 211 67 253 48 292 64 306 61 358 74 423 57 449 64 513 46 550 54 610 33 640 43V128H0Z"
        />
        <path
          opacity=".6"
          d="M0 48 31 57 55 55 117 77 148 70 175 76 250 63 296 78 318 73 355 85 436 66 474 70 555 48 579 54 640 23V128H0Z"
        />
        <path d="M0 61Q58 65 132 88T312 94L410 81 452 83 546 60 595 62 640 46V128H0Z" />
      </svg>
      <div
        className={`relative flex items-center justify-center gap-2 px-3 ${shared ? "capsule" : ""} ${
          look.dockLayout === "fullWidth" ? "w-full" : ""
        }`}
        style={{ height, marginBottom: margin, zoom: 0.68 }}
      >
        {look.widgets.length > 0 && (
          <div
            className="capsule flex h-full items-center gap-3 px-4"
            data-surface={surface(look, "widgetBackground")}
          >
            <Activity size={26} className="text-accent" />
            <Wifi size={18} />
            <span className="font-semibold tabular-nums">02:18</span>
          </div>
        )}
        {look.island.enabled && (
          <div
            className="capsule flex h-full items-center gap-2 px-4"
            data-surface={surface(look, "islandBackground")}
          >
            <Volume1 size={19} /> 42
          </div>
        )}
        {look.launcherButton && (
          <div
            className="capsule grid h-full place-items-center"
            style={{ width: height }}
            data-surface={surface(look, "controlBackground")}
          >
            <LayoutGrid size={19} />
          </div>
        )}
        <div
          className="capsule flex h-full items-center px-2.5"
          data-surface={surface(look, "appBackground")}
        >
          {samples.map(({ Icon, color }, i) => (
            <span key={color} style={{ width: slot }} className="relative grid h-full place-items-center">
              <span className="app-icon -translate-y-px">
                {apps[i] ? (
                  <AppImage id={apps[i].id} size={icon} />
                ) : (
                  <span
                    className="grid place-items-center rounded-[24%] text-white"
                    style={{ width: icon, height: icon, background: color }}
                  >
                    <Icon size={icon * 0.65} />
                  </span>
                )}
              </span>
              {i !== 3 && (
                <span
                  className={`running-mark absolute rounded-full ${
                    look.indicatorStyle === "dots" ? "bottom-[3px] h-1" : "bottom-1.5 h-[3px]"
                  } ${i === 1 ? "bg-accent" : "bg-ink-muted"}`}
                  style={{ width: indicatorWidth(look.indicatorStyle, i === 1, 1) }}
                />
              )}
            </span>
          ))}
        </div>
        <div
          className="capsule grid h-full place-items-center"
          style={{ width: height }}
          data-surface={surface(look, "controlBackground")}
        >
          <SlidersHorizontal size={18} />
        </div>
      </div>
    </div>
  );
}

export function DockStyle() {
  const [look, change] = usePreferences();
  const selected = matchingPreset(look);
  return (
    <>
      <section aria-label="Dock style" className="border-line bg-card mb-5 overflow-hidden rounded-xl border">
        <div className="relative">
          <Preview look={look} />
          <span className="absolute top-3 left-4 text-[12px] font-semibold text-white forced-colors:text-ink">
            {selected ?? "Custom"}
          </span>
        </div>
        <div role="group" aria-label="Dock presets" className="grid grid-cols-3 gap-1.5 p-2.5">
          {presetNames.map((name) => {
            const Symbol = symbols[name];
            const active = selected === name;
            return (
              <button
                key={name}
                type="button"
                aria-pressed={active}
                onClick={() => change(presets[name])}
                className={`flex h-9 items-center gap-2 rounded-lg border px-2.5 text-[12px] transition-colors ${
                  active ? "border-accent bg-accent/10" : "border-line hover:bg-tint/6"
                }`}
              >
                <Symbol size={15} className={active ? "text-accent" : "text-ink-muted"} />
                {name}
                {active && <Check size={14} className="text-accent ml-auto" />}
              </button>
            );
          })}
        </div>
      </section>
      <Card title="Backgrounds">
        <Row title="Layout">
          <Segmented
            label="Dock layout"
            value={look.dockLayout}
            options={[
              { value: "capsules", name: "Separate" },
              { value: "unified", name: "Unified" },
              { value: "fullWidth", name: "Full width" },
            ]}
            onChange={(dockLayout) => change({ dockLayout })}
          />
        </Row>
        {look.dockLayout === "capsules" && (
          <>
            <SwitchRow
              title="Applications"
              checked={look.appBackground}
              onChange={(appBackground) => change({ appBackground })}
            />
            <SwitchRow
              title="Widgets"
              checked={look.widgetBackground}
              onChange={(widgetBackground) => change({ widgetBackground })}
            />
            <SwitchRow
              title="Dynamic Island"
              hint="Expanded controls keep their background"
              checked={look.islandBackground}
              onChange={(islandBackground) => change({ islandBackground })}
            />
            <SwitchRow
              title="Launcher and options"
              checked={look.controlBackground}
              onChange={(controlBackground) => change({ controlBackground })}
            />
          </>
        )}
      </Card>
    </>
  );
}
