import { usePreferences } from "../../stores/settingsStore";
import type { WallpaperSection } from "../../types/ipc";
import { WALLPAPER_SECTIONS } from "../../utils/wallpapers";
import { Card, Row, SwitchRow } from "./controls";

/** What the hub's Wallpapers page may ask the internet for. */
export function WallpaperSettings() {
  const [{ onlineWallpapers, dailyWallpaper }, change] = usePreferences();
  return (
    <Card title="Wallpapers">
      <SwitchRow
        title="Online wallpapers"
        hint="Uses the internet. Your own pictures work without it"
        checked={onlineWallpapers}
        onChange={(onlineWallpapers) => change({ onlineWallpapers })}
      />
      {onlineWallpapers && (
        <Row title="New one every day" hint="On every display. Your own wallpaper is kept to go back to">
          <div className="flex max-w-[330px] flex-wrap justify-end gap-1.5" role="radiogroup" aria-label="New one every day">
            {([{ value: null, name: "Off" }, ...WALLPAPER_SECTIONS] as { value: WallpaperSection | null; name: string }[]).map(
              ({ value, name }) => (
                <button
                  key={name}
                  type="button"
                  role="radio"
                  aria-checked={value === dailyWallpaper}
                  className={`h-7 rounded-full px-3 text-[12px] transition-colors duration-150 ${
                    value === dailyWallpaper
                      ? "bg-accent text-on-accent font-semibold"
                      : "bg-tint/8 text-ink-muted hover:text-ink hover:bg-tint/14"
                  }`}
                  onClick={() => change({ dailyWallpaper: value })}
                >
                  {name}
                </button>
              ),
            )}
          </div>
        </Row>
      )}
      <div className="text-ink-muted px-4 py-3 text-[12px] leading-[18px]">
        The pictures come from Wallhaven (only those marked safe for work), Bing, and Unsplash through Picsum. They see
        your IP address, the section or picture you open and the size of your display. They are asked
        only while you look, and once a day for the new one. Copies are kept on this computer and go when they get old.
      </div>
    </Card>
  );
}
