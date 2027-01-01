import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { selectWallpaper, useWallpaperStore, watchWallpapers } from "../../stores/wallpaperStore";
import type { Wallpaper } from "../../types/ipc";
import { useMotionTokens } from "../../hooks/useShape";
import { Problem } from "./parts";
import { Desk } from "./wallpapers/Desk";
import { Gallery } from "./wallpapers/Gallery";
import { Preview, type Start } from "./wallpapers/Preview";

/** Of the page, on both sides. */
const MARGIN = 20;

export default function WallpapersPage() {
  const selected = useWallpaperStore((state) => state.selected);
  const list = useWallpaperStore((state) => state.lists[state.section]);
  const recent = useWallpaperStore((state) => state.view?.recent);
  const problem = useWallpaperStore((state) => state.problem);
  const { fade } = useMotionTokens();
  const page = useRef<HTMLDivElement>(null);
  const [start, setStart] = useState<Start | null>(null);

  useEffect(watchWallpapers, []);

  const open = (picture: Wallpaper, from: HTMLElement) => {
    const [outer, inner] = [page.current?.getBoundingClientRect(), from.getBoundingClientRect()];
    if (outer) {
      const width = outer.width - 2 * MARGIN;
      setStart({
        x: inner.left - outer.left - MARGIN,
        y: inner.top - outer.top,
        scaleX: inner.width / width,
        scaleY: inner.height / ((width * 9) / 16),
      });
    }
    selectWallpaper(picture);
  };
  const close = () => {
    const last = selected?.id;
    setStart(null);
    selectWallpaper(null);
    // The one that was looked at last, which may not be where it began.
    requestAnimationFrame(() => {
      const tile = [...(page.current?.querySelectorAll<HTMLElement>("[data-picture]") ?? [])].findLast(
        (element) => element.dataset.picture === last,
      );
      tile?.focus({ preventScroll: true });
      tile?.scrollIntoView({ block: "nearest" });
    });
  };
  const from = [list, recent].find((list) => list?.some(({ id }) => id === selected?.id)) ?? [];

  return (
    // The page scrolls by itself, so that a large picture can lie over it.
    <div ref={page} className="relative -mx-5 h-[calc(100%+20px)]">
      <motion.div
        inert={selected !== null}
        className="menu-scroll absolute inset-0 overflow-y-auto px-5 pb-5"
        animate={{ opacity: selected ? 0 : 1 }}
        transition={fade}
      >
        {problem && list && <Problem>{problem}</Problem>}
        <Desk onOpen={open} />
        <Gallery onOpen={open} />
      </motion.div>
      <AnimatePresence>
        {selected && <Preview key="preview" picture={selected} list={from} start={start} onClose={close} />}
      </AnimatePresence>
    </div>
  );
}
