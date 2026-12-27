import { AppWindow } from "lucide-react";
import { useAppIcon } from "../../hooks/useAppIcon";

interface AppImageProps {
  id: string;
  size: number;
  wanted?: boolean;
  /** There is nothing to read an icon from now, but there may be later. */
  gone?: boolean;
}

/** An application's own icon, or a neutral one when it has none. */
export function AppImage({ id, size, wanted = true, gone = false }: AppImageProps) {
  const icon = useAppIcon(id, wanted && !gone);
  return (
    <span className="block shrink-0" style={{ width: size, height: size }}>
      {icon && <img src={icon} alt="" draggable={false} className="size-full object-contain" />}
      {(icon === null || (gone && !icon)) && <AppWindow className="text-ink-muted size-full" strokeWidth={1.25} />}
    </span>
  );
}
