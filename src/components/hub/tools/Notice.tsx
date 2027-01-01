import { type Tool, useToolsStore } from "../../../stores/toolsStore";

/** What happened last, in the tile it is about. */
export function Notice({ tool, className = "" }: { tool: Tool; className?: string }) {
  const notice = useToolsStore((state) => state.notice);
  const own = notice?.tool === tool ? notice : null;
  return (
    <p role="status" className={`${own?.problem ? "text-warning" : "text-ink-muted"} ${own ? className : ""}`}>
      {own?.text}
    </p>
  );
}
