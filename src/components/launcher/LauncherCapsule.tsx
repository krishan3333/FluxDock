import { LayoutGrid } from "lucide-react";
import { toggleLauncher, useLauncherStore } from "../../stores/launcherStore";
import { useShape } from "../../hooks/useShape";
import { Capsule } from "../common/Capsule";

export function LauncherCapsule() {
  const { height } = useShape();
  const open = useLauncherStore((state) => state.open);
  return (
    <Capsule background="controlBackground" label="Launcher" width={height}>
      <button
        type="button"
        data-launcher-button
        aria-label="Applications"
        aria-haspopup="dialog"
        aria-expanded={open}
        className={`grid size-full place-items-center rounded-(--capsule-radius) transition duration-150 hover:bg-tint/5 active:scale-90 ${
          open ? "text-accent" : "text-ink-muted hover:text-ink"
        }`}
        onClick={toggleLauncher}
      >
        <LayoutGrid size={19} strokeWidth={1.75} />
      </button>
    </Capsule>
  );
}
