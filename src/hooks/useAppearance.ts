import { useLayoutEffect } from "react";
import { useDockStore } from "../stores/dockStore";
import { shapeOf } from "../utils/shape";

/** What Windows lets through the capsules when it can and cannot blur. */
const BLURRED = { least: 0, most: 1 };
const PLAIN = { least: 0.84, most: 1 };

/** Turns the preferences into the variables `styles/index.css` works with. */
export function useAppearance() {
  const preferences = useDockStore((state) => state.preferences);
  const surroundings = useDockStore((state) => state.surroundings);
  const nativeBackdrop = useDockStore((state) => state.nativeBackdrop);

  useLayoutEffect(() => {
    const root = document.documentElement;
    const shape = shapeOf(preferences);
    const { theme, accentSource, accentColor, transparency, performanceMode, reduceMotion } = preferences;
    const light = theme === "system" ? surroundings.light : theme === "light";
    // Without blur, what is behind would make text hard to read.
    const range = nativeBackdrop ? BLURRED : PLAIN;
    const tint = range.most - (range.most - range.least) * (transparency / 100);

    root.dataset.theme = light ? "light" : "dark";
    root.toggleAttribute("data-bright-wallpaper", surroundings.lightBottom ?? light);
    root.toggleAttribute("data-calm", reduceMotion || performanceMode);
    root.toggleAttribute("data-flat", performanceMode);
    root.toggleAttribute("data-icon-shadow", preferences.iconShadow && !performanceMode);
    const variables = {
      "--seed": (accentSource === "wallpaper" && surroundings.wallpaper) || accentColor,
      // Dark text on a see-through light surface needs more of the surface.
      "--tint": String(light ? 1 - (1 - tint) * 0.6 : tint),
      "--dock-height": `${shape.height}px`,
      "--dock-margin": `${shape.margin}px`,
      "--capsule-radius": `${shape.radius}px`,
    };
    for (const [name, value] of Object.entries(variables)) root.style.setProperty(name, value);
  }, [preferences, surroundings, nativeBackdrop]);
}
