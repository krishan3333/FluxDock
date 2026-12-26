import { AppWindow } from "lucide-react";
import { useAppIcon } from "../../hooks/useAppIcon";

/** An application's own icon, or a neutral one when it has none. */
export function AppImage({ id, size, wanted = true }: { id: string; size: number; wanted?: boolean }) {
  const icon = useAppIcon(id, wanted);
  return (
    <span className="block shrink-0" style={{ width: size, height: size }}>
      {icon && <img src={icon} alt="" draggable={false} className="size-full object-contain" />}
      {icon === null && <AppWindow className="text-ink-muted size-full" strokeWidth={1.25} />}
    </span>
  );
}
