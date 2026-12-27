import { Bell } from "lucide-react";
import { useIslandStore } from "../../stores/islandStore";
import type { Notice } from "../../types/ipc";
import { describeNotice, NOTICE_HEIGHT, NOTICES_TITLE_HEIGHT } from "../../utils/island";
import { AppImage } from "../common/AppImage";

export function NoticeImage({ notice, size }: { notice: Notice; size: number }) {
  if (notice.app) return <AppImage id={notice.app} size={size} />;
  return (
    <span className="grid shrink-0 place-items-center" style={{ width: size, height: size }}>
      <Bell size={17} strokeWidth={1.75} className="text-accent" />
    </span>
  );
}

/**
 * Who it is from, what it is about and how it begins. The direction follows the
 * text, or an Arabic or Hebrew one would lose its beginning instead of its end.
 */
export function NoticeText({ notice }: { notice: Notice }) {
  const title = notice.title || notice.name || "Notification";
  return (
    <div className="min-w-0 flex-1 text-left">
      <div className="flex items-baseline gap-2">
        <span dir="auto" className="truncate">
          {title}
        </span>
        {notice.name && notice.name !== title && (
          <span dir="auto" className="text-ink-muted ml-auto max-w-[40%] shrink-0 truncate text-[11px]">
            {notice.name}
          </span>
        )}
      </div>
      {notice.text && (
        <div dir="auto" className="text-ink-muted truncate text-[11px]">
          {notice.text}
        </div>
      )}
    </div>
  );
}

/** The latest few, above the controls. */
export function NoticeList() {
  const notices = useIslandStore((state) => state.notices);
  const openNotice = useIslandStore((state) => state.openNotice);
  const clearNotices = useIslandStore((state) => state.clearNotices);
  if (notices.length === 0) return null;
  return (
    <section aria-label="Notifications" className="shrink-0">
      <div className="flex items-center justify-between px-2" style={{ height: NOTICES_TITLE_HEIGHT }}>
        <h2 className="text-ink-muted text-[11px]">Notifications</h2>
        <button
          type="button"
          aria-label="Clear notifications here"
          className="text-ink-muted hover:text-ink -mr-1 rounded-full px-2 text-[11px] transition-colors duration-150 hover:bg-tint/10"
          onClick={clearNotices}
        >
          Clear
        </button>
      </div>
      {notices.map((notice) => (
        <button
          key={notice.id}
          type="button"
          aria-label={describeNotice(notice)}
          className="flex w-full items-center gap-2.5 rounded-xl px-2 transition-colors duration-150 hover:bg-tint/8"
          style={{ height: NOTICE_HEIGHT }}
          onClick={() => openNotice(notice)}
        >
          <NoticeImage notice={notice} size={26} />
          <NoticeText notice={notice} />
        </button>
      ))}
    </section>
  );
}
