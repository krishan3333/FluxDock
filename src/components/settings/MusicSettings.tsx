import { usePreferences } from "../../stores/settingsStore";
import { LYRICS_HINT } from "../../utils/lyrics";
import { Card, SwitchRow } from "./controls";

export function MusicSettings() {
  const [{ lyrics, lyricsOnIsland }, change] = usePreferences();
  return (
    <Card title="Lyrics">
      <SwitchRow
        title="Show the words of songs"
        hint="On the Music page of the hub. Uses the internet"
        checked={lyrics}
        onChange={(lyrics) => change({ lyrics })}
      />
      <SwitchRow
        title="Show the line being sung on the dock"
        hint="In the Dynamic Island, instead of the artist"
        checked={lyrics && lyricsOnIsland}
        disabled={!lyrics}
        onChange={(lyricsOnIsland) => change({ lyricsOnIsland })}
      />
      <div className="text-ink-muted px-4 py-3 text-[12px] leading-[18px]">
        {LYRICS_HINT} It is asked once for each song, and only while its words are on screen. They are kept until
        FluxDock is closed.
      </div>
    </Card>
  );
}
