import { EyeOff, FolderOpen, Trash2 } from "lucide-react";
import { bin } from "../../services/bin";
import { useBinStore } from "../../stores/binStore";
import { useDockStore } from "../../stores/dockStore";
import { tellProblem } from "../../stores/dropStore";
import { MenuHeading, MenuItem } from "../common/Menu";

export function BinItems({ close }: { close: () => void }) {
  const full = useBinStore((state) => state.full);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const select = (action: () => Promise<void>) => () => {
    close();
    action().catch((error: unknown) => tellProblem({ kind: "bin" }, error));
  };
  return (
    <>
      <MenuHeading>{full ? "Recycle Bin" : "Recycle Bin is empty"}</MenuHeading>
      <MenuItem icon={FolderOpen} onSelect={select(bin.open)}>
        Open
      </MenuItem>
      {full && (
        <MenuItem icon={Trash2} onSelect={select(bin.empty)}>
          Empty Recycle Bin…
        </MenuItem>
      )}
      <MenuItem icon={EyeOff} onSelect={select(() => setPreferences({ bin: false }))}>
        Hide from dock
      </MenuItem>
    </>
  );
}
