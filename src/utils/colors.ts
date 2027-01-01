/** What people write colours as. */
export interface ColorTexts {
  hex: string;
  rgb: string;
  hsl: string;
}

function parts(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

export function colorTexts(hex: string): ColorTexts {
  const [red, green, blue] = parts(hex);
  const [r, g, b] = [red / 255, green / 255, blue / 255];
  const [most, least] = [Math.max(r, g, b), Math.min(r, g, b)];
  const range = most - least;
  const light = (most + least) / 2;
  const saturation = range === 0 ? 0 : range / (1 - Math.abs(2 * light - 1));
  let hue = 0;
  if (range > 0) {
    if (most === r) hue = ((g - b) / range + 6) % 6;
    else if (most === g) hue = (b - r) / range + 2;
    else hue = (r - g) / range + 4;
  }
  const percent = (part: number) => `${Math.round(part * 100)}%`;
  return {
    hex: hex.toUpperCase(),
    rgb: `rgb(${red}, ${green}, ${blue})`,
    hsl: `hsl(${Math.round(hue * 60) % 360}, ${percent(saturation)}, ${percent(light)})`,
  };
}

const MOST = 8;

/** Latest first, each of them once. */
export const withColor = (colors: readonly string[], color: string) =>
  [color, ...colors.filter((known) => known !== color)].slice(0, MOST);
