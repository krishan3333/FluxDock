import { FileText, OctagonX } from "lucide-react";
import { useEffect, useLayoutEffect, useState } from "react";
import { usePicture } from "../../hooks/usePicture";
import { appMenu } from "../../services/appMenu";
import { refreshRegions } from "../../services/regions";
import { tellProblem } from "../../stores/dropStore";
import type { JumpItem, JumpSection } from "../../types/ipc";
import { useDoubt } from "../../utils/confirm";
import { MenuHeading, MenuItem, MenuSeparator } from "../common/Menu";

/**
 * The recent files and tasks Windows shows for an application. It stands at the top
 * of the menu, so that nothing below it moves when it arrives.
 */
export function JumpList({ appId, close }: { appId: string; close: () => void }) {
  const [sections, setSections] = useState<JumpSection[]>([]);
  useEffect(() => {
    let current = true;
    appMenu.jumpList(appId).then(
      (found) => current && setSections(found ?? []),
      (error: unknown) => console.warn("No jump list for", appId, error),
    );
    return () => {
      current = false;
    };
  }, [appId]);
  useLayoutEffect(refreshRegions, [sections]);

  if (sections.length === 0) return null;
  return (
    <>
      <div data-jump-list className="menu-scroll max-h-[336px] min-h-24 shrink overflow-y-auto">
        {sections.map((section, at) => (
          <div key={at} role="group" aria-label={section.title || "More"}>
            {at > 0 && !section.title && <MenuSeparator />}
            {section.title && <MenuHeading>{section.title}</MenuHeading>}
            {section.items.map((item, index) => (
              <MenuItem
                key={index}
                onSelect={() => {
                  close();
                  appMenu
                    .openJumpItem(appId, at, index)
                    .catch((error: unknown) => tellProblem({ kind: "app", id: appId }, error));
                }}
              >
                <JumpLabel item={item} />
              </MenuItem>
            ))}
          </div>
        ))}
      </div>
      <MenuSeparator />
    </>
  );
}

function JumpLabel({ item: { name, icon } }: { item: JumpItem }) {
  const url = usePicture(icon && `jump:${icon}`, () => appMenu.jumpIcon(icon!));
  return (
    <span className="flex items-center gap-2.5">
      <span className="grid size-4 shrink-0 place-items-center">
        {url ? (
          <img src={url} alt="" draggable={false} className="size-4 object-contain" />
        ) : (
          <FileText size={15} strokeWidth={1.75} className="text-ink-muted" />
        )}
      </span>
      <span className="truncate">{name}</span>
    </span>
  );
}

/** How long the question stays before it is taken as a no. */
const CONFIRM_MS = 5_000;

/** Not there for what cannot be ended, such as parts of Windows. */
export function EndTask({ appId, close }: { appId: string; close: () => void }) {
  const [possible, setPossible] = useState(false);
  const [asking, setAsking] = useState(false);
  const doubt = useDoubt();
  useEffect(() => {
    let current = true;
    appMenu.canEnd(appId).then(
      (can) => current && setPossible(can === true),
      () => undefined, // It has just ended by itself.
    );
    return () => {
      current = false;
    };
  }, [appId]);
  useEffect(() => {
    if (!asking) return;
    const timer = setTimeout(() => setAsking(false), CONFIRM_MS);
    return () => clearTimeout(timer);
  }, [asking]);
  useLayoutEffect(refreshRegions, [possible]);

  if (!possible) return null;
  return (
    <MenuItem
      icon={OctagonX}
      onKeyDown={doubt.onKeyDown}
      onSelect={() => {
        if (!asking) {
          doubt.ask();
          return setAsking(true);
        }
        if (doubt.isTooSoon()) return;
        close();
        appMenu.end(appId).catch((error: unknown) => tellProblem({ kind: "app", id: appId }, error));
      }}
    >
      <span aria-live="polite" className={asking ? "text-warning font-semibold" : ""}>
        {asking ? "End it without saving?" : "End task"}
      </span>
    </MenuItem>
  );
}
