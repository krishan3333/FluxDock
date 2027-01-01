import { Check, Image, Pipette, X } from "lucide-react";
import { type ComponentProps, type ReactNode, useEffect, useMemo, useState } from "react";
import { dock } from "../../services/dock";
import { settings } from "../../services/settings";
import { useDockStore } from "../../stores/dockStore";
import {
  attempt,
  resetSettings,
  setLaunchOnStartup,
  usePreferences,
  useSettingsStore,
} from "../../stores/settingsStore";
import type { IslandPreferences, Widget } from "../../types/ipc";
import { showPiece } from "../../utils/places";
import { WIDGETS } from "../../utils/widgets";
import { hasBackground } from "../../utils/appearance";
import { AppImage } from "../common/AppImage";
import { HUB_PAGES } from "../hub/tabs";
import { ShortcutButton } from "../launcher/ShortcutButton";
import { AppPicker } from "./AppPicker";
import { BackupSettings } from "./BackupSettings";
import { Button, Card, RangeRow, Row, Segmented, Switch, SwitchRow } from "./controls";
import { NotificationRows } from "./NotificationRows";
import { ReorderList } from "./ReorderList";
import { AttentionRow, IconSettings, PartRows, ShelfSettings } from "./DockExtras";
import { DockStyle } from "./DockStyle";
import { ScreenTimeSettings } from "./ScreenTimeSettings";
import { CalendarSettings } from "./CalendarSettings";
import { MusicSettings } from "./MusicSettings";
import { WallpaperSettings } from "./WallpaperSettings";
import { WeatherSettings } from "./WeatherSettings";

interface ShortcutRowProps {
  name: ComponentProps<typeof ShortcutButton>["name"];
  title: string;
  hint?: string;
}

/** Says beside the shortcut itself why new keys were refused. */
function ShortcutRow({ name, title, hint }: ShortcutRowProps) {
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <Row title={title} hint={problem ?? hint}>
      <ShortcutButton name={name} onProblem={setProblem} />
    </Row>
  );
}

export function General() {
  const [preferences, change] = usePreferences();
  const launchOnStartup = useSettingsStore((state) => state.launchOnStartup);
  const displays = useDockStore((state) => state.displays);
  const current = displays.find((display) => display.current);
  return (
    <>
      <Card title="Behaviour">
        <SwitchRow title="Launch on startup" checked={launchOnStartup} onChange={setLaunchOnStartup} />
        <SwitchRow
          title="Hide automatically"
          hint="Move the pointer to the bottom edge of the screen to bring the dock back"
          checked={preferences.autoHide}
          onChange={(autoHide) => change({ autoHide })}
        />
        <AttentionRow />
        <SwitchRow
          title="Always on top"
          checked={preferences.alwaysOnTop}
          onChange={(alwaysOnTop) => change({ alwaysOnTop })}
        />
        <SwitchRow
          title="Hide for fullscreen applications"
          hint="Such as games, videos and presentations"
          checked={preferences.hideInFullscreen}
          onChange={(hideInFullscreen) => change({ hideInFullscreen })}
        />
      </Card>
      <Card title="Position">
        <Row title="Along the bottom edge">
          <Segmented
            label="Position along the bottom edge"
            value={preferences.alignment}
            options={[
              { value: "left", name: "Left" },
              { value: "center", name: "Centre" },
              { value: "right", name: "Right" },
            ]}
            onChange={(alignment) => change({ alignment })}
          />
        </Row>
        {displays.length > 1 && current && (
          <Row title="Display" hint={`${current.width} × ${current.height}`}>
            <Segmented
              label="Display"
              value={current.id}
              options={displays.map(({ id, number }) => ({ value: id, name: String(number) }))}
              onChange={(id) => {
                const primary = displays.find((display) => display.id === id)?.primary;
                change({ display: primary ? null : id });
              }}
            />
          </Row>
        )}
      </Card>
      <Card title="Launcher">
        <ShortcutRow name="launcherShortcut" title="Keyboard shortcut" hint="Click it, then press the new keys" />
        <SwitchRow
          title="Show the launcher button"
          checked={preferences.launcherButton}
          onChange={(launcherButton) => change({ launcherButton })}
        />
        <Row title="Web search" hint="Opens in your browser, and only when you choose it">
          <Segmented
            label="Web search"
            value={preferences.webSearch}
            options={[
              { value: "off", name: "Off" },
              { value: "google", name: "Google" },
              { value: "bing", name: "Bing" },
              { value: "duckDuckGo", name: "DuckDuckGo" },
            ]}
            onChange={(webSearch) => change({ webSearch })}
          />
        </Row>
        <SwitchRow
          title="Show recent files"
          hint="From the list Windows keeps itself"
          checked={preferences.recentFiles}
          onChange={(recentFiles) => change({ recentFiles })}
        />
      </Card>
      <Card title="More shortcuts">
        <ShortcutRow
          name="switcherShortcut"
          title="Switch windows"
          hint="Hold the first key and press the other again for the next window"
        />
        <ShortcutRow
          name="previewShortcut"
          title="Preview a file"
          hint="Shows the file that is selected in File Explorer"
        />
        <ShortcutRow name="hubShortcut" title="Open the hub" />
        <SwitchRow
          title="Open dock apps with Alt+Shift+1 to 9"
          hint="In the order of the dock"
          checked={preferences.appNumbers}
          onChange={(appNumbers) => change({ appNumbers })}
        />
      </Card>
      <Card title="Hub">
        <div role="group" aria-label="Pages of the hub" className="flex flex-wrap gap-2 px-4 py-3.5">
          {HUB_PAGES.map(({ tab, name, icon: Icon }) => {
            const shown = !preferences.hiddenTabs.includes(tab);
            return (
              <button
                key={tab}
                type="button"
                role="switch"
                aria-checked={shown}
                // One page has to stay.
                disabled={shown && preferences.hiddenTabs.length === HUB_PAGES.length - 1}
                className={`flex h-8 items-center gap-2 rounded-full px-3 text-[12px] transition-colors duration-150 ${
                  shown ? "bg-accent text-on-accent font-semibold" : "text-ink-muted hover:text-ink bg-tint/8"
                }`}
                onClick={() =>
                  change({
                    hiddenTabs: shown
                      ? [...preferences.hiddenTabs, tab]
                      : preferences.hiddenTabs.filter((other) => other !== tab),
                  })
                }
              >
                <Icon size={14} strokeWidth={2} />
                {name}
              </button>
            );
          })}
        </div>
      </Card>
      <Card title="Clipboard history">
        <SwitchRow
          title="Remember what you copy"
          hint="Kept in memory only. Texts you pin are stored encrypted. Turning this off forgets the rest"
          checked={preferences.clipboard}
          onChange={(clipboard) => change({ clipboard })}
        />
        {preferences.clipboard && (
          <ShortcutRow name="clipboardShortcut" title="Keyboard shortcut" hint="Click it, then press the new keys" />
        )}
      </Card>
      <ShelfSettings />
    </>
  );
}

const ACCENTS = [
  { color: "#a78bfa", name: "Violet" },
  { color: "#60a5fa", name: "Blue" },
  { color: "#2dd4bf", name: "Teal" },
  { color: "#4ade80", name: "Green" },
  { color: "#fbbf24", name: "Amber" },
  { color: "#fb7185", name: "Coral" },
  { color: "#f472b6", name: "Pink" },
];

export function Appearance() {
  const [preferences, change] = usePreferences();
  const nativeBackdrop = useDockStore((state) => state.nativeBackdrop);
  const background = hasBackground(preferences);
  const blurMissing = preferences.blur && !nativeBackdrop && !preferences.performanceMode && background;
  return (
    <>
      <DockStyle />
      <Card title="Colours">
        <Row title="Theme" hint="System follows the Windows taskbar">
          <Segmented
            label="Theme"
            value={preferences.theme}
            options={[
              { value: "system", name: "System" },
              { value: "dark", name: "Dark" },
              { value: "light", name: "Light" },
            ]}
            onChange={(theme) => change({ theme })}
          />
        </Row>
        <AccentRow />
      </Card>
      <Card title="Glass">
        <RangeRow
          title="Transparency"
          disabled={!background}
          hint={background ? undefined : "Turn on a background to use glass"}
          value={preferences.transparency}
          min={0}
          max={100}
          unit="%"
          onChange={(transparency) => change({ transparency })}
        />
        <SwitchRow
          title="Blur what is behind the dock"
          hint={
            !background
              ? "No backgrounds to blur"
              : preferences.performanceMode
                ? "Off in performance mode"
                : blurMissing
                  ? "Unavailable while transparency effects are off in Windows"
                  : "Windows sets how strong it is"
          }
          checked={background && preferences.blur && !preferences.performanceMode}
          disabled={!background || preferences.performanceMode}
          onChange={(blur) => change({ blur })}
        />
      </Card>
      <Card title="Application icons">
        <Row title="Running indicators">
          <Segmented
            label="Running indicators"
            value={preferences.indicatorStyle}
            options={[
              { value: "adaptive", name: "Auto" },
              { value: "dots", name: "Dots" },
              { value: "lines", name: "Lines" },
              { value: "none", name: "Off" },
            ]}
            onChange={(indicatorStyle) => change({ indicatorStyle })}
          />
        </Row>
        <SwitchRow
          title="Icon shadows"
          hint={preferences.performanceMode ? "Off in performance mode" : undefined}
          disabled={preferences.performanceMode}
          checked={preferences.iconShadow && !preferences.performanceMode}
          onChange={(iconShadow) => change({ iconShadow })}
        />
        <RangeRow
          title="Icon spacing"
          value={preferences.iconSpacing}
          min={4}
          max={24}
          unit=" px"
          onChange={(iconSpacing) => change({ iconSpacing })}
        />
      </Card>
      <Card title="Size">
        <RangeRow
          title="Dock size"
          value={preferences.dockSize}
          min={48}
          max={72}
          unit=" px"
          onChange={(dockSize) => change({ dockSize })}
        />
        <RangeRow
          title="Icon size"
          hint={preferences.iconSize > preferences.dockSize - 16 ? "Limited by the dock size" : undefined}
          value={preferences.iconSize}
          min={24}
          max={48}
          unit=" px"
          onChange={(iconSize) => change({ iconSize })}
        />
        <RangeRow
          title="Corner radius"
          value={preferences.cornerRadius}
          min={0}
          max={36}
          unit=" px"
          onChange={(cornerRadius) => change({ cornerRadius })}
        />
        <RangeRow
          title="Space below the dock"
          value={preferences.bottomMargin}
          min={0}
          max={48}
          unit=" px"
          onChange={(bottomMargin) => change({ bottomMargin })}
        />
      </Card>
    </>
  );
}

function AccentRow() {
  const [{ accentSource, accentColor }, change] = usePreferences();
  const wallpaper = useDockStore((state) => state.surroundings.wallpaper);
  const custom = accentSource === "custom" && !ACCENTS.some(({ color }) => color === accentColor);
  return (
    <Row title="Accent colour" hint={wallpaper ? undefined : "Your wallpaper has no colour to use"}>
      <div role="radiogroup" aria-label="Accent colour" className="flex gap-2">
        <Swatch
          name="From the wallpaper"
          color={wallpaper ?? "transparent"}
          selected={accentSource === "wallpaper"}
          disabled={!wallpaper}
          icon={<Image size={13} strokeWidth={2} />}
          onSelect={() => change({ accentSource: "wallpaper" })}
        />
        {ACCENTS.map(({ color, name }) => (
          <Swatch
            key={color}
            name={name}
            color={color}
            selected={accentSource === "custom" && color === accentColor}
            onSelect={() => change({ accentSource: "custom", accentColor: color })}
          />
        ))}
        <label
          title="Your own colour"
          className={`border-line relative grid size-6 place-items-center rounded-full border ${custom ? "ring-ink ring-2" : ""}`}
          style={custom ? { background: accentColor, color: "#17131f" } : undefined}
        >
          <Pipette size={12} strokeWidth={2} />
          <input
            type="color"
            aria-label="Your own colour"
            value={accentColor}
            className="absolute inset-0 size-full opacity-0"
            onChange={(event) => change({ accentSource: "custom", accentColor: event.target.value })}
          />
        </label>
      </div>
    </Row>
  );
}

interface SwatchProps {
  name: string;
  color: string;
  selected: boolean;
  disabled?: boolean;
  icon?: ReactNode;
  onSelect: () => void;
}

function Swatch({ name, color, selected, disabled, icon, onSelect }: SwatchProps) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      aria-label={name}
      title={name}
      disabled={disabled}
      className={`grid size-6 place-items-center rounded-full text-[#17131f] transition duration-150 enabled:hover:scale-110 enabled:active:scale-95 disabled:opacity-40 ${
        selected ? "ring-ink ring-2" : ""
      } ${disabled ? "border-line text-ink-muted border" : ""}`}
      style={{ background: color }}
      onClick={onSelect}
    >
      {icon ?? (selected && <Check size={13} strokeWidth={3} />)}
    </button>
  );
}

export function Animations() {
  const [preferences, change] = usePreferences();
  const calm = preferences.reduceMotion || preferences.performanceMode;
  return (
    <>
      <Card title="Movement">
        <SwitchRow
          title="Reduce motion"
          hint={
            preferences.performanceMode
              ? "On in performance mode"
              : "Also on whenever animation effects are off in Windows"
          }
          checked={calm}
          disabled={preferences.performanceMode}
          onChange={(reduceMotion) => change({ reduceMotion })}
        />
        <RangeRow
          title="Speed"
          value={preferences.animationSpeed}
          min={50}
          max={200}
          step={5}
          unit="%"
          disabled={calm}
          onChange={(animationSpeed) => change({ animationSpeed })}
        />
        <RangeRow
          title="Springiness"
          hint="How far things swing past where they stop"
          value={preferences.springiness}
          min={0}
          max={100}
          step={5}
          unit="%"
          disabled={calm}
          onChange={(springiness) => change({ springiness })}
        />
      </Card>
      <Card title="Icons">
        <SwitchRow
          title="Magnify icons under the pointer"
          checked={preferences.magnification}
          disabled={calm}
          onChange={(magnification) => change({ magnification })}
        />
        <RangeRow
          title="Magnified size"
          value={preferences.magnificationScale}
          min={105}
          max={160}
          unit="%"
          disabled={calm || !preferences.magnification}
          onChange={(magnificationScale) => change({ magnificationScale })}
        />
      </Card>
    </>
  );
}

const ISLAND_PARTS: { part: keyof IslandPreferences; title: string; hint?: string }[] = [
  { part: "media", title: "Music and videos" },
  { part: "volume", title: "Volume changes" },
  { part: "inUse", title: "Programs using the microphone or camera" },
  { part: "microphone", title: "Microphone muted or on" },
  { part: "battery", title: "Charger and low battery" },
  { part: "brightness", title: "Brightness changes" },
  {
    part: "capsLock",
    title: "Caps Lock on or off",
    hint: "Every other key is ignored, and none is looked at while a window fills its screen",
  },
  { part: "bluetooth", title: "Bluetooth devices that connect" },
  { part: "bluetoothGone", title: "Bluetooth devices that disconnect" },
  { part: "wifi", title: "Wi-Fi networks joined or left" },
];

export function Widgets() {
  const [preferences, change] = usePreferences();
  const { widgets, island, tray } = preferences;
  const info = useMemo(() => new Map(WIDGETS.map((item) => [item.widget, item])), []);
  const row = (widget: Widget) => {
    const { name, icon: Icon } = info.get(widget)!;
    return (
      <>
        <Icon size={16} strokeWidth={1.75} className="text-ink-muted shrink-0" />
        <span className="flex-1 pl-1">{name}</span>
        <Switch
          label={name}
          checked={widgets.includes(widget)}
          onChange={() => change(showPiece(preferences, widget, !widgets.includes(widget)))}
        />
      </>
    );
  };
  const off = WIDGETS.filter(({ widget }) => !widgets.includes(widget));
  return (
    <>
      <Card title="Arrangement">
        <Row title="Move the parts of the dock" hint="Drag them on the dock itself, also to the edges of the screen">
          <Button onClick={() => void attempt(settings.editDock())}>Edit dock</Button>
        </Row>
        <SwitchRow
          title="App tray"
          hint="An arrow that opens the icons of background apps"
          checked={tray}
          onChange={(tray) => change({ tray })}
        />
        <PartRows />
      </Card>
      <Card title="Widgets, from left to right">
        {widgets.length > 0 && (
          <ReorderList
            label="Shown widgets"
            items={widgets}
            name={(widget) => info.get(widget)!.name}
            render={row}
            onReorder={(widgets) => change({ widgets })}
          />
        )}
        {off.map(({ widget }) => (
          <div key={widget} className="flex h-12 items-center gap-2 pr-4 pl-[38px]">
            {row(widget)}
          </div>
        ))}
      </Card>
      <WeatherSettings />
      <ScreenTimeSettings />
      <CalendarSettings />
      <MusicSettings />
      <WallpaperSettings />
      <Card title="Dynamic Island">
        <SwitchRow
          title="Show the Dynamic Island"
          checked={island.enabled}
          onChange={(enabled) => change({ island: { ...island, enabled } })}
        />
        {ISLAND_PARTS.map(({ part, title, hint }) => (
          <SwitchRow
            key={part}
            title={title}
            hint={hint}
            checked={island[part]}
            disabled={!island.enabled}
            onChange={(shown) => change({ island: { ...island, [part]: shown } })}
          />
        ))}
        <NotificationRows
          checked={island.notifications}
          disabled={!island.enabled}
          onChange={(notifications) => change({ island: { ...island, notifications } })}
        />
      </Card>
    </>
  );
}

export function Applications() {
  const [preferences, change] = usePreferences();
  const apps = useDockStore((state) => state.apps);
  const hidden = useDockStore((state) => state.hidden);
  const reorderApps = useDockStore((state) => state.reorderApps);
  const pinned = useMemo(() => apps.filter((app) => app.pinned), [apps]);
  const pinnedIds = useMemo(() => pinned.map(({ id }) => id), [pinned]);
  const hiddenIds = useMemo(() => hidden.map(({ id }) => id), [hidden]);
  const nameOf = (id: string) => pinned.find((app) => app.id === id)?.name ?? "";

  return (
    <>
      <Card title="Pinned">
        {pinnedIds.length > 0 && (
          <ReorderList
            label="Pinned applications"
            items={pinnedIds}
            name={nameOf}
            render={(id) => (
              <>
                <AppImage id={id} size={22} />
                <span className="min-w-0 flex-1 truncate pl-1">{nameOf(id)}</span>
                <RemoveButton label={`Unpin ${nameOf(id)}`} onClick={() => void attempt(dock.setPinned(id, false))} />
              </>
            )}
            onReorder={reorderApps}
          />
        )}
        <AppPicker
          label="Pin an application"
          except={pinnedIds}
          onPick={(id) => void attempt(dock.setPinned(id, true))}
        />
      </Card>
      <Card title="Running">
        <SwitchRow
          title="Show running applications"
          hint="Pinned ones always show their windows"
          checked={preferences.runningApps}
          onChange={(runningApps) => change({ runningApps })}
        />
        <SwitchRow
          title="Group windows"
          hint="One icon for each application instead of one for each window"
          checked={preferences.groupWindows}
          onChange={(groupWindows) => change({ groupWindows })}
        />
      </Card>
      <IconSettings />
      <Card title="Hidden from the dock">
        {hidden.map(({ id, name }) => (
          <div key={id} className="flex h-12 items-center gap-2 pr-4 pl-4">
            <AppImage id={id} size={22} />
            <span className="min-w-0 flex-1 truncate pl-1">{name}</span>
            <RemoveButton
              label={`Show ${name} again`}
              onClick={() => void attempt(dock.setExcluded(id, false))}
            />
          </div>
        ))}
        <AppPicker
          label="Hide an application"
          except={hiddenIds}
          onPick={(id) => void attempt(dock.setExcluded(id, true))}
        />
      </Card>
    </>
  );
}

function RemoveButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className="text-ink-muted hover:text-ink hover:bg-tint/10 grid size-7 shrink-0 place-items-center rounded-md transition-colors duration-150"
      onClick={onClick}
    >
      <X size={15} strokeWidth={1.75} />
    </button>
  );
}

/** How long the question stays before it is taken as a no. */
const CONFIRM_MS = 5000;

export function Advanced() {
  const [preferences, change] = usePreferences();
  const version = useSettingsStore((state) => state.version);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    if (!asking) return;
    const timer = setTimeout(() => setAsking(false), CONFIRM_MS);
    return () => clearTimeout(timer);
  }, [asking]);

  return (
    <>
      <Card title="Performance">
        <SwitchRow
          title="Performance mode"
          hint="Turns off blur, shadows and movement"
          checked={preferences.performanceMode}
          onChange={(performanceMode) => change({ performanceMode })}
        />
      </Card>
      <BackupSettings />
      <Card title="Maintenance">
        <Row title="Log" hint="Warnings and errors, kept on this computer only">
          <Button onClick={() => void attempt(settings.openLog())}>Open log</Button>
        </Row>
        <Row title="Reset settings" hint="Pinned and hidden applications stay as they are">
          <Button
            primary={asking}
            onClick={() => {
              if (asking) resetSettings();
              setAsking(!asking);
            }}
          >
            {asking ? "Reset everything?" : "Reset"}
          </Button>
        </Row>
      </Card>
      <Card title={version && `FluxDock ${version}`}>
        <Row title="Restart">
          <Button onClick={() => void attempt(dock.restart())}>Restart</Button>
        </Row>
        <Row title="Quit" hint="The Windows taskbar comes back">
          <Button onClick={() => void attempt(dock.quit())}>Quit</Button>
        </Row>
      </Card>
    </>
  );
}
