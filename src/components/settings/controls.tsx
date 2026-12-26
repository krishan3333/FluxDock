import { motion } from "motion/react";
import { type ReactNode, useId } from "react";
import { Slider } from "../common/Slider";

export function Card({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="mb-5">
      {title && <h2 className="text-ink-muted mb-1.5 px-1 text-[12px]">{title}</h2>}
      <div className="border-line bg-card divide-line divide-y rounded-xl border">{children}</div>
    </section>
  );
}

interface RowProps {
  title: string;
  hint?: ReactNode;
  children: ReactNode;
}

export function Row({ title, hint, children }: RowProps) {
  return (
    <div className="flex min-h-14 items-center gap-4 px-4 py-2.5">
      <div className="min-w-0 flex-1">
        <div>{title}</div>
        {hint && <div className="text-ink-muted mt-0.5 text-[12px] leading-4">{hint}</div>}
      </div>
      {children}
    </div>
  );
}

interface SwitchProps {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function Switch({ label, checked, disabled, onChange }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-label={label}
      aria-checked={checked}
      disabled={disabled}
      className={`flex h-[22px] w-10 shrink-0 items-center rounded-full p-[3px] transition-colors duration-150 disabled:opacity-40 ${
        checked ? "bg-accent justify-end" : "bg-tint/18 enabled:hover:bg-tint/24 justify-start"
      }`}
      onClick={() => onChange(!checked)}
    >
      <motion.span
        layout="position"
        className={`size-4 rounded-full ${checked ? "bg-on-accent" : "bg-ink"}`}
      />
    </button>
  );
}

export function SwitchRow({ title, hint, ...rest }: Omit<SwitchProps, "label"> & Omit<RowProps, "children">) {
  return (
    <Row title={title} hint={hint}>
      <Switch label={title} {...rest} />
    </Row>
  );
}

interface SegmentedProps<T extends string> {
  label: string;
  value: T;
  options: readonly { value: T; name: string }[];
  onChange: (value: T) => void;
}

/** A few choices side by side. Arrow keys move, as in any radio group. */
export function Segmented<T extends string>({ label, value, options, onChange }: SegmentedProps<T>) {
  const id = useId();
  return (
    <div role="radiogroup" aria-label={label} className="bg-tint/8 flex shrink-0 rounded-lg p-[3px]">
      {options.map((option, index) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          tabIndex={option.value === value ? 0 : -1}
          className={`relative h-7 rounded-md px-3.5 text-[12px] transition-colors duration-150 ${
            option.value === value ? "" : "text-ink-muted hover:text-ink"
          }`}
          onClick={() => onChange(option.value)}
          onKeyDown={(event) => {
            const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
            if (!by) return;
            event.preventDefault();
            const next = (index + by + options.length) % options.length;
            onChange(options[next]!.value);
            (event.currentTarget.parentElement!.children[next] as HTMLElement).focus();
          }}
        >
          {option.value === value && (
            <motion.span layoutId={id} className="bg-chosen absolute inset-0 rounded-md shadow-sm" />
          )}
          <span className="relative z-10">{option.name}</span>
        </button>
      ))}
    </div>
  );
}

interface RangeRowProps {
  title: string;
  hint?: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit: string;
  disabled?: boolean;
  onChange: (value: number) => void;
}

export function RangeRow({ title, hint, unit, value, disabled = false, ...slider }: RangeRowProps) {
  const text = `${value}${unit}`;
  return (
    <Row title={title} hint={hint}>
      <div inert={disabled} className={`flex w-64 items-center gap-3 ${disabled ? "opacity-40" : ""}`}>
        <Slider label={title} value={value} valueText={text} {...slider} />
        <span className="text-ink-muted w-12 shrink-0 text-right tabular-nums">{text}</span>
      </div>
    </Row>
  );
}

interface ButtonProps {
  children: ReactNode;
  primary?: boolean;
  onClick: () => void;
}

export function Button({ children, primary = false, onClick }: ButtonProps) {
  return (
    <button
      type="button"
      className={`h-8 shrink-0 rounded-lg px-3.5 text-[12px] transition duration-150 active:scale-[0.97] ${
        primary ? "bg-accent text-on-accent font-semibold hover:brightness-110" : "bg-tint/8 hover:bg-tint/14"
      }`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
