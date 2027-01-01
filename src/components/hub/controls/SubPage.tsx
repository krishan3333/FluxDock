import { ArrowLeft } from "lucide-react";
import type { ReactNode } from "react";
import type { SystemPage } from "../../../types/ipc";
import { openPage } from "../../cards/Card";

export type SubPageName = "wifi" | "bluetooth" | "sound" | "accessibility" | "screens";

export interface SubPageProps {
  onBack: () => void;
}

interface Props extends SubPageProps {
  title: string;
  /** At the end of the title's line. */
  aside?: ReactNode;
  /** The whole page in Windows. */
  link?: [SystemPage, string];
  children: ReactNode;
}

/** More about one of the controls. Escape goes back too. */
export function SubPage({ title, aside, link, onBack, children }: Props) {
  return (
    <section aria-label={title}>
      <div className="mb-3 flex h-9 items-center gap-2">
        <button
          type="button"
          autoFocus
          aria-label="Back to all controls"
          className="grid size-9 place-items-center rounded-full bg-tint/8 transition duration-150 hover:bg-tint/14 active:scale-90"
          onClick={onBack}
        >
          <ArrowLeft size={17} strokeWidth={1.9} />
        </button>
        <h3 className="flex-1 pl-1 text-[15px] font-semibold">{title}</h3>
        {aside}
      </div>
      {children}
      {link && (
        <button
          type="button"
          className="text-ink-muted hover:text-ink mt-2 h-8 rounded-lg px-2 transition-colors duration-100 hover:bg-tint/8"
          onClick={() => openPage(link[0])}
        >
          {link[1]}
        </button>
      )}
    </section>
  );
}
