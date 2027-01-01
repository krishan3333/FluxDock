import { useEffect, useRef, useState } from "react";
import { useDockStore } from "../stores/dockStore";

/** Long enough to notice which application it is. */
const BRIEFLY = 6_000;

/** Whether an application that asks for the user brings an auto-hiding dock out. */
export function useAttention(): boolean {
  const reaction = useDockStore((state) => state.preferences.onAttention ?? "briefly");
  const asking = useDockStore((state) =>
    state.apps
      .filter((app) => app.attention)
      .map(({ id }) => id)
      .join("\n"),
  );
  const known = useRef<string[]>([]);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [calling, setCalling] = useState(false);

  useEffect(() => {
    const ids = asking ? asking.split("\n") : [];
    const news = ids.some((id) => !known.current.includes(id));
    known.current = ids;
    if (!news && ids.length > 0) return;
    clearTimeout(timer.current);
    setCalling(news);
    if (news) timer.current = setTimeout(setCalling, BRIEFLY, false);
  }, [asking]);
  useEffect(() => () => clearTimeout(timer.current), []);

  if (reaction === "stayHidden") return false;
  return reaction === "untilSeen" ? asking !== "" : calling;
}
