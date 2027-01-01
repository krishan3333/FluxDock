import { Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { usePicture } from "../../hooks/usePicture";
import { useHoverLabel } from "../../hooks/useHoverLabel";
import { bin } from "../../services/bin";
import { useBinStore } from "../../stores/binStore";
import { useDockStore } from "../../stores/dockStore";
import { tellProblem, useDropStore } from "../../stores/dropStore";
import { Capsule } from "../common/Capsule";
import { Tooltip } from "../dock/Tooltip";

const PADDING = 8;
const BUTTON = 40;
const ICON = 30;

export const BIN_WIDTH = PADDING * 2 + BUTTON;

/** Windows' Recycle Bin, with the picture the user's own theme has for it. */
export function BinCapsule() {
  const full = useBinStore((state) => state.full);
  const aimed = useDropStore((state) => state.target?.kind === "bin");
  const problem = useDropStore(({ problem }) => (problem?.on.kind === "bin" ? problem.text : null));
  const { shown, hover, leave } = useHoverLabel();
  const menuOpen = useDockStore((state) => state.menu !== null);
  const openMenu = useDockStore((state) => state.openMenu);
  const url = usePicture(full ? "bin:full" : "bin:empty", () => bin.icon(full));
  const label = aimed ? "Drop to delete" : (problem ?? (shown && !menuOpen ? "Recycle Bin" : null));
  return (
    <Capsule background="widgetBackground" label="Recycle Bin" width={BIN_WIDTH}>
      <div className="absolute inset-y-0 flex" style={{ left: PADDING }} onPointerLeave={leave}>
        <button
          type="button"
          data-bin=""
          aria-label={`Recycle Bin, ${full ? "not empty" : "empty"}`}
          className={`my-1.5 grid place-items-center rounded-[18px] transition duration-150 active:scale-95 ${
            aimed ? "bg-warning/20 ring-warning ring-2" : "hover:bg-tint/6"
          }`}
          style={{ width: BUTTON }}
          onPointerEnter={() => hover("bin")}
          onClick={() => void bin.open().catch((error: unknown) => tellProblem({ kind: "bin" }, error))}
          onContextMenu={(event) => {
            const box = event.currentTarget.getBoundingClientRect();
            openMenu({ kind: "bin", anchor: box.left + box.width / 2 });
          }}
        >
          <motion.span className="grid place-items-center" animate={{ scale: aimed ? 1.14 : 1 }}>
            {url ? (
              <img src={url} alt="" draggable={false} width={ICON} height={ICON} />
            ) : (
              <Trash2 size={19} strokeWidth={1.75} className={full ? "" : "text-ink-muted"} />
            )}
          </motion.span>
        </button>
        <AnimatePresence>{label && <Tooltip key="tooltip" text={label} x={BUTTON / 2} />}</AnimatePresence>
      </div>
    </Capsule>
  );
}
