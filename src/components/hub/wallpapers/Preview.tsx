import { ArrowLeft, Check, ChevronLeft, ChevronRight, ExternalLink, Loader } from "lucide-react";
import { motion } from "motion/react";
import { type KeyboardEvent, useState } from "react";
import { useShownPicture } from "../../../hooks/useShownPicture";
import { useMotionTokens } from "../../../hooks/useShape";
import { dock } from "../../../services/dock";
import { closeLauncher } from "../../../stores/launcherStore";
import { largePictures, putUp, selectWallpaper, smallPictures, useWallpaperStore } from "../../../stores/wallpaperStore";
import type { Wallpaper } from "../../../types/ipc";
import { credits, neighbour, shownOn, wallpaperSize, wallpaperTitle } from "../../../utils/wallpapers";
import { Choice, HubButton, Problem } from "../parts";
import { ON_PICTURE } from "./Picture";

/** Where the small picture was, from where the large one grows. */
export type Start = Record<"x" | "y" | "scaleX" | "scaleY", number>;

interface PreviewProps {
  picture: Wallpaper;
  /** What it was chosen from. */
  list: readonly Wallpaper[];
  start: Start | null;
  onClose: () => void;
}

const ROUND = `${ON_PICTURE} grid size-9 place-items-center transition duration-150 hover:bg-surface active:scale-90`;

/** One picture, large, with who made it and where to put it. */
export function Preview({ picture, list, start, onClose }: PreviewProps) {
  const { id } = picture;
  const view = useWallpaperStore((state) => state.view);
  const busy = useWallpaperStore((state) => state.busy);
  const problem = useWallpaperStore((state) => state.problem);
  const [display, setDisplay] = useState("all");
  const { fade, spring } = useMotionTokens();
  const large = useShownPicture(largePictures, { kind: "picture", id, large: true }, id);
  const small = useShownPicture(smallPictures, { kind: "picture", id, large: false }, id);

  const displays = view?.displays ?? [];
  const target = displays.length > 1 && display !== "all" ? display : null;
  const isShown = target ? displays.some((it) => it.id === target && it.picture === id) : shownOn(view, id) === "all";
  const step = (by: 1 | -1) => {
    const next = neighbour(list, id, by);
    if (next) selectWallpaper(next);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") onClose();
    else if (event.key === "ArrowRight" && !isChoice(event.target)) step(1);
    else if (event.key === "ArrowLeft" && !isChoice(event.target)) step(-1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  const openSite = (address: string) => {
    closeLauncher(false);
    dock.openPlace("site", address).catch((error: unknown) => console.error("Could not open the site", error));
  };
  const title = wallpaperTitle(picture);

  return (
    <motion.div
      role="group"
      aria-label={title}
      className="absolute inset-0 flex flex-col px-5 pb-5"
      exit={{ opacity: 0, transition: fade }}
      onKeyDown={onKeyDown}
    >
      {/* Its own light, falling on the panel around it. */}
      {small && (
        <motion.img
          key={`light:${id}`}
          src={small}
          alt=""
          aria-hidden
          className="pointer-events-none absolute inset-x-5 top-4 h-[330px] w-[calc(100%-40px)] rounded-[40px] object-cover blur-3xl saturate-150"
          initial={{ opacity: 0 }}
          animate={{ opacity: 0.6 }}
          transition={fade}
        />
      )}
      <motion.div
        className="bg-tint/8 relative aspect-video w-full shrink-0 overflow-hidden rounded-[18px]"
        style={{ originX: 0, originY: 0, ...(picture.color && { background: picture.color }) }}
        initial={start ?? { opacity: 0, scale: 0.96 }}
        animate={{ x: 0, y: 0, scaleX: 1, scaleY: 1, scale: 1, opacity: 1 }}
        transition={spring}
      >
        {small && <img src={small} alt="" draggable={false} className="absolute inset-0 size-full object-cover" />}
        {large && (
          <img key={large} src={large} alt={title} draggable={false} className="picture-enter absolute inset-0 size-full object-cover" />
        )}
        {large === undefined && (
          <span role="status" className={`${ON_PICTURE} absolute right-3 bottom-3 flex h-7 items-center gap-2 px-3 text-[11px]`}>
            <Loader size={12} className="animate-spin" />
            Loading it in full
          </span>
        )}
        <button type="button" aria-label="Back to all pictures" title="Back" className={`${ROUND} absolute top-3 left-3`} onClick={onClose}>
          <ArrowLeft size={17} strokeWidth={1.9} />
        </button>
        {list.length > 1 && (
          <>
            <button type="button" aria-label="Previous picture" className={`${ROUND} absolute inset-y-0 left-3 my-auto`} onClick={() => step(-1)}>
              <ChevronLeft size={18} strokeWidth={1.9} />
            </button>
            <button type="button" aria-label="Next picture" className={`${ROUND} absolute inset-y-0 right-3 my-auto`} onClick={() => step(1)}>
              <ChevronRight size={18} strokeWidth={1.9} />
            </button>
          </>
        )}
      </motion.div>

      <motion.div
        className="relative flex min-h-0 flex-1 items-center gap-5 pt-3"
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0 }}
        transition={fade}
      >
        <div className="min-w-0 flex-1" aria-live="polite">
          <h3 className="truncate text-[16px] leading-6 font-semibold">{title}</h3>
          <p className="text-ink-muted truncate">
            {[picture.about, wallpaperSize(picture)].filter(Boolean).join(" · ")}
          </p>
          <p className="text-ink-muted mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px]">
            {credits(picture).map(({ text, address }) =>
              address ? (
                <button
                  key={text}
                  type="button"
                  role="link"
                  className="hover:text-ink inline-flex items-center gap-1 underline underline-offset-2"
                  onClick={() => openSite(address)}
                >
                  {text}
                  <ExternalLink size={11} strokeWidth={1.9} />
                </button>
              ) : (
                <span key={text}>{text}</span>
              ),
            )}
          </p>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-2">
          {displays.length > 1 && (
            <Choice
              label="Where to put it"
              value={display}
              options={[{ value: "all", name: "All" }, ...displays.map(({ id, number }) => ({ value: id, name: `Display ${number}` }))]}
              onChange={setDisplay}
            />
          )}
          <HubButton
            // The button that was pressed has gone.
            autoFocus
            primary={!isShown}
            className="h-10! min-w-44 px-5! text-[13px]"
            aria-disabled={busy !== null || isShown}
            onClick={() => {
              if (!isShown) void putUp(id, target);
            }}
          >
            {busy === id ? (
              <Loader size={15} className="animate-spin" />
            ) : (
              isShown && <Check size={15} strokeWidth={2.2} />
            )}
            {busy === id ? "Putting it up" : isShown ? "On your desktop" : "Set as wallpaper"}
          </HubButton>
        </div>
      </motion.div>
      {problem && (
        <div className="absolute inset-x-8 top-16">
          <Problem>{problem}</Problem>
        </div>
      )}
    </motion.div>
  );
}

/** The arrow keys move between its options. */
const isChoice = (target: EventTarget) => target instanceof Element && target.closest("[role=radiogroup]") !== null;
