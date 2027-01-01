// The building blocks of the hub's pages, so that they look like one thing.
import type { LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode } from "react";

interface SectionProps {
  title?: string;
  /** At the end of the title's line. */
  aside?: ReactNode;
  className?: string;
  children: ReactNode;
}

/** A group with a small heading. */
export function Section({ title, aside, className = "", children }: SectionProps) {
  return (
    <section aria-label={title} className={`mb-4 last:mb-0 ${className}`}>
      {(title || aside) && (
        <div className="mb-2 flex h-6 items-center justify-between gap-3 px-1">
          <h3 className="text-ink-muted text-[11px] font-semibold tracking-wide">{title}</h3>
          {aside}
        </div>
      )}
      {children}
    </section>
  );
}

/** A card. Lists in it want `p-1.5` and rows of `ListRow`. */
export function Tile({ className = "p-4", children }: { className?: string; children: ReactNode }) {
  return <div className={`tile ${className}`}>{children}</div>;
}

interface SwitchTileProps {
  icon: LucideIcon;
  name: string;
  /** What it is set to, such as the name of the network. */
  detail?: string;
  on: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
  /** Opens more about it. */
  onMore?: () => void;
  moreIcon?: LucideIcon;
  /** The name of what that opens, to find the button again afterwards. */
  opens?: string;
}

/** A large switch, lit in the user's colour while it is on. */
export function SwitchTile({ icon: Icon, name, detail, on, disabled, onChange, onMore, moreIcon: More, opens }: SwitchTileProps) {
  return (
    <div className={`tile h-[68px] transition-opacity duration-150 ${disabled ? "opacity-45" : ""}`}>
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={detail ? `${name}, ${detail}` : name}
        disabled={disabled}
        className="flex size-full items-center gap-3 rounded-[16px] px-3 text-left transition duration-150 enabled:hover:bg-tint/5 enabled:active:scale-[0.98]"
        onClick={() => onChange(!on)}
      >
        <span
          className={`grid size-10 shrink-0 place-items-center rounded-full transition-colors duration-200 ${
            on ? "from-accent to-accent-2 text-on-accent bg-linear-to-br" : "bg-tint/10"
          }`}
        >
          <Icon size={18} strokeWidth={1.9} />
        </span>
        <span className={`min-w-0 flex-1 ${onMore ? "pr-7" : ""}`}>
          <span className="block truncate text-[13px] font-medium">{name}</span>
          <span className="text-ink-muted block truncate text-[11px]">{detail ?? (on ? "On" : "Off")}</span>
        </span>
      </button>
      {onMore && More && (
        <button
          type="button"
          aria-label={`More about ${name}`}
          data-opens={opens}
          className="text-ink-muted hover:text-ink absolute top-1/2 right-2 grid size-8 -translate-y-1/2 place-items-center rounded-full transition duration-150 hover:bg-tint/10 active:scale-90"
          onClick={onMore}
        >
          <More size={16} strokeWidth={1.9} />
        </button>
      )}
    </div>
  );
}

/** A number worth reading from afar. */
export function Stat({ label, value, detail }: { label: string; value: string; detail?: ReactNode }) {
  return (
    <div className="min-w-0">
      <div className="text-ink-muted truncate text-[11px]">{label}</div>
      <div className="truncate text-[22px] leading-7 font-semibold tabular-nums">{value}</div>
      {detail && <div className="text-ink-muted truncate text-[11px]">{detail}</div>}
    </div>
  );
}

interface ListRowProps {
  image?: ReactNode;
  title: string;
  detail?: string;
  /** At the end, such as a number or buttons. */
  aside?: ReactNode;
  onClick?: () => void;
}

export function ListRow({ image, title, detail, aside, onClick }: ListRowProps) {
  const text = (
    <>
      {image}
      <span className="min-w-0 flex-1">
        <span className="block truncate">{title}</span>
        {detail && <span className="text-ink-muted block truncate text-[11px]">{detail}</span>}
      </span>
    </>
  );
  const shape = "flex min-w-0 flex-1 items-center gap-3 rounded-[10px] px-2.5 text-left";
  return (
    <div className="flex h-11 items-center gap-1 rounded-[10px] transition-colors duration-100 hover:bg-tint/7">
      {onClick ? (
        <button type="button" className={`${shape} h-full`} onClick={onClick}>
          {text}
        </button>
      ) : (
        <div className={shape}>{text}</div>
      )}
      {aside && <div className="flex shrink-0 items-center gap-1 pr-2">{aside}</div>}
    </div>
  );
}

interface HubButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  primary?: boolean;
  icon?: LucideIcon;
}

export function HubButton({ primary, icon: Icon, className = "", children, ...button }: HubButtonProps) {
  return (
    <button
      type="button"
      className={`inline-flex h-8 shrink-0 items-center justify-center gap-2 rounded-full px-3.5 transition duration-150 enabled:active:scale-95 disabled:opacity-45 ${
        primary
          ? "from-accent to-accent-2 text-on-accent bg-linear-to-br font-semibold enabled:hover:brightness-110"
          : "bg-tint/9 enabled:hover:bg-tint/14"
      } ${className}`}
      {...button}
    >
      {Icon && <Icon size={15} strokeWidth={1.9} />}
      {children}
    </button>
  );
}

interface ChoiceProps<T extends string> {
  label: string;
  value: T;
  options: readonly { value: T; name: string }[];
  onChange: (value: T) => void;
}

/** One of a few, side by side. */
export function Choice<T extends string>({ label, value, options, onChange }: ChoiceProps<T>) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex rounded-full bg-tint/8 p-0.5">
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          className={`h-7 rounded-full px-3 transition-colors duration-150 ${
            option.value === value ? "bg-accent text-on-accent font-semibold" : "text-ink-muted hover:text-ink"
          }`}
          onClick={() => onChange(option.value)}
        >
          {option.name}
        </button>
      ))}
    </div>
  );
}

export function TextField({ className = "", ...input }: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <input
      type="text"
      autoComplete="off"
      spellCheck={false}
      className={`placeholder:text-ink-muted focus:ring-accent h-9 min-w-0 rounded-xl bg-tint/8 px-3 ring-1 ring-tint/8 outline-none transition-shadow duration-150 focus:ring-2 ${className}`}
      {...input}
    />
  );
}

interface EmptyProps {
  icon: LucideIcon;
  title: string;
  /** What to do about it. */
  children?: ReactNode;
}

/** Instead of a page with nothing on it. */
export function Empty({ icon: Icon, title, children }: EmptyProps) {
  return (
    <div className="flex h-full min-h-48 flex-col items-center justify-center gap-1.5 px-10 text-center">
      <span className="bg-accent/14 text-accent mb-2 grid size-14 place-items-center rounded-full">
        <Icon size={26} strokeWidth={1.5} />
      </span>
      <span className="text-[14px] font-semibold">{title}</span>
      {children && <div className="text-ink-muted max-w-80 leading-relaxed">{children}</div>}
    </div>
  );
}

/** What went wrong, in words for the user. */
export function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="text-warning bg-warning/10 mb-3 rounded-xl px-3 py-2">
      {children}
    </p>
  );
}
