import type { LucideIcon } from "lucide-react";

interface IconButtonProps {
  icon: LucideIcon;
  label: string;
  size?: number;
  /** Draws the icon solid, for transport controls. */
  filled?: boolean;
  disabled?: boolean;
  className?: string;
  onClick: () => void;
}

export function IconButton(props: IconButtonProps) {
  const { icon: Icon, label, size = 17, filled = false, disabled, className = "size-8", onClick } = props;
  return (
    <button
      type="button"
      aria-label={label}
      disabled={disabled}
      className={`pointer-events-auto grid shrink-0 place-items-center rounded-full transition duration-150 enabled:hover:bg-white/10 enabled:active:scale-90 disabled:opacity-35 ${className}`}
      onClick={onClick}
    >
      <Icon size={size} strokeWidth={1.75} fill={filled ? "currentColor" : "none"} />
    </button>
  );
}
