import { ChevronLeft, ChevronRight, ExternalLink, File, Folder, FolderOpen, MousePointerClick } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { files } from "../../services/files";
import { showFile } from "../../stores/launcherActions";
import { stepFile, useFilePreviewStore } from "../../stores/filePreviewStore";
import { closeLauncher, useLauncherStore } from "../../stores/launcherStore";
import { useSystemStore } from "../../stores/systemStore";
import type { FilePreview } from "../../types/ipc";
import { formatSize, shortFolder } from "../../utils/files";
import { AppImage } from "../common/AppImage";
import { IconButton } from "../common/IconButton";
import { Empty, HubButton } from "../hub/parts";
import { Panel } from "../launcher/Panel";

/** Shows the file that is selected in File Explorer. */
export function FilePreviewPanel() {
  const preview = useFilePreviewStore((state) => state.preview);
  const problem = useLauncherStore((state) => state.problem);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => body.current?.focus(), []);

  const open = async () => {
    if (!preview) return;
    try {
      await files.open(preview.file.id);
      closeLauncher(false);
    } catch (error) {
      useLauncherStore.setState({ problem: String(error) });
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const onButton = event.target instanceof HTMLButtonElement;
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (event.key === "Escape" || (event.key === " " && !onButton)) closeLauncher();
    else if (step) void stepFile(step);
    else if (event.key === "Enter" && !onButton) void open();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <Panel label="File preview" centered width={820} height={592} onKeyDown={onKeyDown}>
      {preview && (
        <header className="border-line flex h-15 shrink-0 items-center gap-3 border-b px-4">
          <AppImage id={`found:${preview.file.id}`} size={30} />
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-[14px] font-semibold">{preview.file.name}</h2>
            <p role={problem ? "alert" : undefined} className={`truncate text-[11px] ${problem ? "text-warning" : "text-ink-muted"}`}>
              {problem ?? <Details preview={preview} />}
            </p>
          </div>
          <IconButton icon={ChevronLeft} label="Previous file" onClick={() => void stepFile(-1)} />
          <IconButton icon={ChevronRight} label="Next file" onClick={() => void stepFile(1)} />
          <IconButton icon={FolderOpen} label="Show in folder" onClick={() => void showFile(preview.file.id)} />
          <HubButton primary icon={ExternalLink} onClick={() => void open()}>
            Open
          </HubButton>
        </header>
      )}
      <div ref={body} tabIndex={-1} className="menu-scroll min-h-0 flex-1 overflow-y-auto outline-none">
        {preview ? (
          <Content key={preview.file.id} preview={preview} />
        ) : (
          <Empty icon={MousePointerClick} title="Nothing is selected">
            Select a file in File Explorer or on the desktop, then press the shortcut again.
          </Empty>
        )}
      </div>
    </Panel>
  );
}

function Details({ preview: { file, size, modified, entries } }: { preview: FilePreview }) {
  const locale = useSystemStore((state) => state.region?.locale);
  return [
    shortFolder(file.folder),
    size !== null && formatSize(size, locale),
    entries && (entries.length === 1 ? "1 item" : `${entries.length} items`),
    modified !== null && new Date(modified).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" }),
  ]
    .filter(Boolean)
    .join("  ·  ");
}

function Content({ preview: { file, text, entries } }: { preview: FilePreview }) {
  // Pictures that are written as text, such as SVG, look better as pictures.
  const picture = usePicture(file.id, !entries);
  if (entries?.length === 0) return <Empty icon={Folder} title="This folder is empty" />;
  if (entries) {
    return (
      <ul className="columns-2 gap-4 p-4">
        {entries.map((entry) => {
          const isFolder = entry.endsWith("\\");
          const Icon = isFolder ? Folder : File;
          return (
            <li key={entry} className="flex h-7 break-inside-avoid items-center gap-2.5">
              <Icon size={15} strokeWidth={1.75} className={`shrink-0 ${isFolder ? "text-accent" : "text-ink-muted"}`} />
              <span className="truncate">{isFolder ? entry.slice(0, -1) : entry}</span>
            </li>
          );
        })}
      </ul>
    );
  }
  if (picture) {
    return (
      <div className="grid size-full place-items-center p-4">
        <img src={picture} alt={file.name} draggable={false} className="max-h-[500px] max-w-full rounded-lg object-contain shadow-lg shadow-black/25" />
      </div>
    );
  }
  if (text !== null) {
    return <pre className="p-5 font-mono text-[12px] leading-[1.6] break-words whitespace-pre-wrap select-text">{text}</pre>;
  }
  // Not known yet: an icon that is replaced at once would only flicker.
  if (picture === undefined) return null;
  return (
    <div className="grid size-full place-items-center">
      <AppImage id={`found:${file.id}`} size={112} />
    </div>
  );
}

/** `undefined` while it is being drawn, `null` when there is none. */
function usePicture(id: number, wanted: boolean): string | null | undefined {
  const [picture, setPicture] = useState<string | null>();
  useEffect(() => {
    if (!wanted) return;
    let url: string | null = null;
    let current = true;
    files
      .picture(id)
      .then((bytes) => {
        if (!current) return;
        url = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
        setPicture(url);
      })
      // Most kinds of files have none.
      .catch(() => current && setPicture(null));
    return () => {
      current = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [id, wanted]);
  return picture;
}
