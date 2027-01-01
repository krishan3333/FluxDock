import { ClipboardPaste, Copy, ImageUp, Loader, ScanText, X } from "lucide-react";
import { clearText, copyText, readText, useToolsStore } from "../../../stores/toolsStore";
import { HubButton, Tile } from "../parts";
import { Notice } from "./Notice";

/** Reads what is written in a picture. */
export function TextTile() {
  const text = useToolsStore((state) => state.text);
  const reading = useToolsStore((state) => state.reading);
  const hasShots = useToolsStore((state) => state.shots.length > 0);
  return (
    <Tile className="flex h-full min-h-[172px] flex-col p-3.5">
      <div className="flex h-8 items-center justify-between gap-2">
        <h3 className="text-[13px] font-semibold">Text from a picture</h3>
        {text !== null && (
          <span className="flex">
            <Small label="Copy the text" icon={Copy} onClick={() => void copyText("text", text)} />
            <Small label="Clear the text" icon={X} onClick={clearText} />
          </span>
        )}
      </div>
      {text !== null ? (
        <textarea
          readOnly
          aria-label="The text that was found"
          value={text}
          className="menu-scroll mt-2 min-h-0 flex-1 resize-none rounded-[10px] bg-tint/6 px-2.5 py-2 leading-[18px] outline-none select-text"
        />
      ) : (
        <>
          <p className="text-ink-muted mt-2 leading-relaxed">
            Windows reads it on this computer, and it is copied for you to paste.
          </p>
          <div className="mt-auto flex flex-wrap gap-2 pt-3">
            {reading ? (
              <span role="status" className="flex h-8 items-center gap-2">
                <Loader size={14} className="animate-spin" />
                Reading
              </span>
            ) : (
              <>
                <HubButton icon={ClipboardPaste} title="A picture that was copied" className="px-3!" onClick={() => void readText("clipboard")}>
                  Clipboard
                </HubButton>
                <HubButton icon={ImageUp} title="Choose a picture" className="px-3!" onClick={() => void readText("dialog")}>
                  File
                </HubButton>
                {hasShots && (
                  <HubButton icon={ScanText} title="The latest screenshot" className="px-3!" onClick={() => void readText("screenshot")}>
                    Screenshot
                  </HubButton>
                )}
              </>
            )}
          </div>
        </>
      )}
      <Notice tool="text" className="mt-2 text-[11px]" />
    </Tile>
  );
}

interface SmallProps {
  label: string;
  icon: typeof Copy;
  onClick: () => void;
}

function Small({ label, icon: Icon, onClick }: SmallProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className="text-ink-muted hover:text-ink grid size-8 place-items-center rounded-full transition duration-150 hover:bg-tint/10 active:scale-90"
      onClick={onClick}
    >
      <Icon size={14} strokeWidth={1.9} />
    </button>
  );
}
