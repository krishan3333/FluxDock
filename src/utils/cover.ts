const HUES = 24;
const SIZE = 32;
/** How much colour a picture needs before one of its colours is taken. */
const LEAST = 0.05;

/**
 * The colour that stands out most in a picture, as an `rgb()`, or `null` if it
 * is all greys. `pixels` are RGBA, as a canvas gives them.
 */
export function coverColour(pixels: ArrayLike<number>): string | null {
  const weights = new Array<number>(HUES).fill(0);
  const sums = Array.from({ length: HUES }, () => [0, 0, 0] as [number, number, number]);
  for (let i = 0; i + 3 < pixels.length; i += 4) {
    const [r, g, b] = [pixels[i]! / 255, pixels[i + 1]! / 255, pixels[i + 2]! / 255];
    const most = Math.max(r, g, b);
    const spread = most - Math.min(r, g, b);
    if (spread < 0.08 || pixels[i + 3]! < 128) continue;
    const sixth = most === r ? ((g - b) / spread + 6) % 6 : most === g ? (b - r) / spread + 2 : (r - g) / spread + 4;
    const hue = Math.floor((sixth / 6) * HUES) % HUES;
    // Strong and bright colours count for more than large dull areas.
    const weight = spread * spread * most;
    weights[hue]! += weight;
    const sum = sums[hue]!;
    sum[0] += r * weight;
    sum[1] += g * weight;
    sum[2] += b * weight;
  }
  // One colour often lies across the border of two.
  const around = weights.map((weight, hue) => weight + weights[(hue + 1) % HUES]! + weights[(hue + HUES - 1) % HUES]!);
  const best = around.indexOf(Math.max(...around));
  if (around[best]! <= (pixels.length / 4) * LEAST * LEAST) return null;
  const mixed = [0, 1, 2].map((part) => {
    const sum = [best - 1, best, best + 1].reduce((sum, hue) => sum + sums[(hue + HUES) % HUES]![part]!, 0);
    return Math.round((sum / around[best]!) * 255);
  });
  return `rgb(${mixed.join(" ")})`;
}

export async function readCover(picture: Blob): Promise<string | null> {
  const bitmap = await createImageBitmap(picture, { resizeWidth: SIZE, resizeHeight: SIZE, resizeQuality: "medium" });
  try {
    const context = new OffscreenCanvas(SIZE, SIZE).getContext("2d");
    if (!context) return null;
    context.drawImage(bitmap, 0, 0);
    return coverColour(context.getImageData(0, 0, SIZE, SIZE).data);
  } finally {
    bitmap.close();
  }
}
