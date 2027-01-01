import {
  Check,
  FileAudio,
  FileImage,
  FileSpreadsheet,
  FileText,
  FileVideo,
  FolderOpen,
  Inbox,
  type LucideIcon,
  Presentation,
  RefreshCw,
  TriangleAlert,
  X,
} from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { useMotionTokens } from "../../../hooks/useShape";
import { useShelfStore } from "../../../stores/shelfStore";
import {
  chooseFiles,
  clearConverting,
  convertTo,
  showConverted,
  stopConverting,
  takeFromShelf,
  useToolsStore,
} from "../../../stores/toolsStore";
import type { Converting, FileKind } from "../../../types/ipc";
import { countKind, describeOutcome, formatName, offerName } from "../../../utils/tools";
import { HubButton, Tile } from "../parts";
import { Notice } from "./Notice";

const ICONS: Record<FileKind, LucideIcon> = {
  picture: FileImage,
  sound: FileAudio,
  video: FileVideo,
  document: FileText,
  pdf: FileText,
  sheet: FileSpreadsheet,
  slides: Presentation,
};

/** From choosing the files to where the new ones are. */
export function ConvertTile() {
  const { chosen, running, outcome } = useToolsStore((state) => state.converting);
  return (
    <Tile className="p-4">
      {running && chosen ? (
        <Working chosen={chosen} running={running} />
      ) : outcome ? (
        <Result outcome={outcome} />
      ) : chosen ? (
        <Formats chosen={chosen} />
      ) : (
        <Start />
      )}
      <Notice tool="convert" className="mt-3" />
    </Tile>
  );
}

interface HeadProps {
  icon: LucideIcon;
  /** How it went, in colour. */
  tone?: "plain" | "done" | "problem";
  title: string;
  detail: ReactNode;
  children?: ReactNode;
}

const TONES = {
  plain: "bg-accent/14 text-accent",
  done: "from-accent to-accent-2 text-on-accent bg-linear-to-br",
  problem: "bg-warning/14 text-warning",
};

function Head({ icon: Icon, tone = "plain", title, detail, children }: HeadProps) {
  return (
    <div className="flex min-h-12 items-center gap-3.5">
      <span className={`grid size-12 shrink-0 place-items-center rounded-[14px] ${TONES[tone]}`}>
        <Icon size={22} strokeWidth={1.6} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-[14px] font-semibold">{title}</div>
        <div className="text-ink-muted mt-0.5 line-clamp-2 leading-[17px]">{detail}</div>
      </div>
      {children}
    </div>
  );
}

function Start() {
  const hasShelved = useShelfStore(({ items }) => items.some(({ kind }) => kind === "file"));
  return (
    <Head
      icon={RefreshCw}
      title="Convert files"
      detail="Pictures, sound, video, PDFs and documents. The new file goes beside the original, which stays as it is."
    >
      <div className="flex shrink-0 gap-2">
        {hasShelved && (
          <HubButton icon={Inbox} className="h-9!" onClick={() => void takeFromShelf()}>
            From the shelf
          </HubButton>
        )}
        <HubButton primary className="h-9!" onClick={() => void chooseFiles()}>
          Choose files
        </HubButton>
      </div>
    </Head>
  );
}

const listNames = (names: readonly string[]) =>
  names.length > 3 ? `${names.slice(0, 2).join(", ")} and ${names.length - 2} more` : names.join(", ");

function Formats({ chosen }: { chosen: NonNullable<Converting["chosen"]> }) {
  const { kind, names, offers, leftOut } = chosen;
  return (
    <>
      <Head icon={ICONS[kind]} title={countKind(kind, names.length)} detail={listNames(names)}>
        <button
          type="button"
          aria-label="Choose no files"
          title="Forget them"
          className="text-ink-muted hover:text-ink grid size-8 shrink-0 place-items-center self-start rounded-full transition duration-150 hover:bg-tint/10 active:scale-90"
          onClick={() => void clearConverting()}
        >
          <X size={16} strokeWidth={1.9} />
        </button>
      </Head>
      {offers.length > 0 ? (
        <div role="group" aria-label="Convert to" className="mt-3.5 flex flex-wrap items-center gap-2">
          <span className="text-ink-muted mr-1">Convert to</span>
          {offers.map((to) => (
            <HubButton key={to} className="hover:bg-accent! hover:text-on-accent!" onClick={() => void convertTo(to)}>
              {offerName(kind, names.length, to)}
            </HubButton>
          ))}
        </div>
      ) : (
        <p className="text-warning mt-3">
          This needs Microsoft Office or LibreOffice, which is free. Neither is installed for files of this kind.
        </p>
      )}
      {leftOut > 0 && (
        <p className="text-ink-muted mt-2.5 text-[11px]">
          {leftOut === 1 ? "1 other file was" : `${leftOut} other files were`} left out, because only files of one kind are
          converted together.
        </p>
      )}
    </>
  );
}

interface WorkingProps {
  chosen: NonNullable<Converting["chosen"]>;
  running: NonNullable<Converting["running"]>;
}

function Working({ chosen: { kind, names }, running: { to, progress } }: WorkingProps) {
  const { spring } = useMotionTokens();
  return (
    <>
      <Head icon={ICONS[kind]} title={`Converting to ${formatName(to)}`} detail={listNames(names)}>
        <span className="text-[20px] font-semibold tabular-nums">{progress}%</span>
        <HubButton className="h-9!" onClick={() => void stopConverting()}>
          Stop
        </HubButton>
      </Head>
      <div
        role="progressbar"
        aria-label="Converting"
        aria-valuenow={progress}
        aria-valuemin={0}
        aria-valuemax={100}
        className="bg-tint/10 mt-3.5 h-1.5 overflow-hidden rounded-full"
      >
        <motion.div
          className="from-accent-2 to-accent h-full origin-left rounded-full bg-linear-to-r"
          initial={false}
          animate={{ scaleX: Math.max(progress, 2) / 100 }}
          transition={spring}
        />
      </div>
    </>
  );
}

function Result({ outcome }: { outcome: NonNullable<Converting["outcome"]> }) {
  const { title, detail } = describeOutcome(outcome);
  const made = outcome.made.length > 0;
  return (
    <div role="status">
      <Head icon={made ? Check : outcome.stopped ? X : TriangleAlert} tone={made ? "done" : outcome.stopped ? "plain" : "problem"} title={title} detail={detail}>
        <div className="flex shrink-0 gap-2">
          <HubButton className="h-9!" onClick={() => void clearConverting()}>
            {made ? "Convert more" : "Start again"}
          </HubButton>
          {made && (
            <HubButton primary icon={FolderOpen} className="h-9!" onClick={() => void showConverted()}>
              Show in folder
            </HubButton>
          )}
        </div>
      </Head>
    </div>
  );
}
