import { ChevronLeft, ChevronRight, Equal, Hourglass, Trash2, TrendingDown, TrendingUp } from "lucide-react";
import { useRef, useState } from "react";
import { screenTime } from "../../services/screenTime";
import { useDockStore } from "../../stores/dockStore";
import { useSystemStore } from "../../stores/systemStore";
import type { ClockFormat, ScreenTime, ScreenTimeKeep } from "../../types/ipc";
import { firstWeekday } from "../../utils/calendar";
import { formatTime } from "../../utils/clock";
import {
  byMonth,
  canMove,
  compare,
  dayName,
  monthName,
  moved,
  type Period,
  periodName,
  type Scale,
  scaled,
  spanOf,
  timeText,
  weekdayName,
} from "../../utils/screenTime";
import { Choice, Empty, HubButton, Problem, Tile } from "./parts";
import { AppTimes } from "./screen-time/AppTimes";
import { Bars } from "./screen-time/Bars";
import { HeatMonth } from "./screen-time/HeatMonth";
import { localToday, useScreenTime } from "./screen-time/useScreenTime";

const SCALES: { value: Scale; name: string }[] = [
  { value: "day", name: "Day" },
  { value: "week", name: "7 days" },
  { value: "month", name: "Month" },
  { value: "year", name: "Year" },
];

const KEPT: Record<ScreenTimeKeep, string> = {
  twoWeeks: "2 weeks",
  threeMonths: "3 months",
  oneYear: "1 year",
  twoYears: "2 years",
};

const TRENDS = { more: TrendingUp, less: TrendingDown, same: Equal };

export default function ScreenTimePage() {
  const on = useDockStore((state) => state.preferences.screenTime);
  const keep = useDockStore((state) => state.preferences.screenTimeKeep);
  const setPreferences = useDockStore((state) => state.setPreferences);
  const region = useSystemStore((state) => state.region);
  const { period, setPeriod, shown, problem, setProblem, load } = useScreenTime(on);

  const turn = (screenTime: boolean) =>
    setPreferences({ screenTime }).then(
      () => setProblem(null),
      (error: unknown) => setProblem(String(error)),
    );

  if (!shown) return problem ? <Problem>{problem}</Problem> : null;
  const { data } = shown;
  if (data.first === null) {
    return (
      <>
        {problem && <Problem>{problem}</Problem>}
        {on ? (
          <Empty icon={Hourglass} title="Counting has begun">
            The applications you use appear here after a minute or two.
          </Empty>
        ) : (
          <Empty icon={Hourglass} title="See where your time goes">
            <p>
              FluxDock can count how long each application is in front while you are at the computer. It keeps their
              names and the time, never titles or websites, and nothing leaves this computer.
            </p>
            <HubButton primary className="mt-4 h-9! px-5!" onClick={() => void turn(true)}>
              Turn on screen time
            </HubButton>
            <p className="mt-3 text-[11px]">You can turn it off and delete everything at any time.</p>
          </Empty>
        )}
      </>
    );
  }

  const today = data.today;
  return (
    <>
      {problem && <Problem>{problem}</Problem>}
      {data.incomplete && <Problem>Some days could not be read just now, so they are missing here</Problem>}
      {!on && (
        <div className="bg-accent/12 mb-3 flex items-center justify-between gap-4 rounded-2xl py-2 pr-2 pl-4">
          Counting is off. This is what was counted before.
          <HubButton primary onClick={() => void turn(true)}>
            Turn on
          </HubButton>
        </div>
      )}
      <div className="mb-3 flex items-center justify-between gap-3">
        <Choice
          label="Length of time"
          value={period.scale}
          options={SCALES}
          onChange={(scale) => setPeriod(scaled(period, scale, today))}
        />
        <div className="flex items-center gap-1">
          <StepButton
            label="Earlier"
            icon={ChevronLeft}
            disabled={!canMove(period, -1, data.first, today)}
            onClick={() => setPeriod(moved(period, -1, today))}
          />
          <span aria-live="polite" className="min-w-28 text-center text-[13px] font-medium tabular-nums">
            {periodName(period, today, region?.locale)}
          </span>
          <StepButton
            label="Later"
            icon={ChevronRight}
            disabled={!canMove(period, 1, data.first, today)}
            onClick={() => setPeriod(moved(period, 1, today))}
          />
        </div>
      </div>
      <Overview period={shown.period} data={data} region={region} onOpen={setPeriod} />
      <AppTimes key={`${shown.period.scale}${spanOf(shown.period)[0]}`} apps={data.apps} />
      <Footer
        on={on}
        keep={KEPT[keep] ?? KEPT.twoWeeks}
        onStop={() => void turn(false)}
        onDelete={() => {
          screenTime.deleteAll().then(
            () => {
              setPeriod({ ...period, at: localToday() });
              void load();
            },
            (error: unknown) => setProblem(String(error)),
          );
        }}
      />
    </>
  );
}

interface StepButtonProps {
  label: string;
  icon: typeof ChevronLeft;
  disabled: boolean;
  onClick: () => void;
}

function StepButton({ label, icon: Icon, disabled, onClick }: StepButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      disabled={disabled}
      className="grid size-8 place-items-center rounded-full transition duration-150 enabled:hover:bg-tint/10 enabled:active:scale-90 disabled:opacity-30"
      onClick={onClick}
    >
      <Icon size={17} strokeWidth={1.9} />
    </button>
  );
}

interface OverviewProps {
  period: Period;
  data: ScreenTime;
  region: ClockFormat | null;
  onOpen: (period: Period) => void;
}

/** The total, what it is compared with, and the chart. */
function Overview({ period, data, region, onOpen }: OverviewProps) {
  const locale = region?.locale;
  const { today } = data;
  const [from, to] = spanOf(period);
  const total = data.days.reduce((sum, { time }) => sum + time, 0);
  const used = data.days.filter(({ time }) => time > 0).length;
  const comparison = compare(period, data);
  const Trend = comparison && TRENDS[comparison.trend];
  const openDay = (day: number) => onOpen({ scale: "day", at: day });
  const summary = `${periodName(period, today, locale)}, ${timeText(total)} in all`;

  const figures = (
    <div className="min-w-0">
      <div className="text-[34px] leading-10 font-semibold tracking-tight tabular-nums">{timeText(total)}</div>
      {comparison && Trend && (
        <div className="text-ink-muted mt-0.5 flex items-center gap-1.5">
          <Trend size={14} strokeWidth={1.9} className="text-accent shrink-0" />
          {comparison.text}
        </div>
      )}
    </div>
  );
  const average = period.scale !== "day" && used > 0 && (
    <Figure label="Average day of use" value={timeText(total / used)} />
  );
  const longest = data.days.reduce<(typeof data.days)[number] | null>(
    (most, day) => (day.time > (most?.time ?? 0) ? day : most),
    null,
  );

  if (period.scale === "month") {
    return (
      <Tile className="mb-4 flex gap-6 p-4">
        <div className="flex min-w-0 flex-1 flex-col">
          {figures}
          <div className="mt-auto flex flex-col gap-3">
            {average}
            {longest && (
              <Figure label="Longest day" value={timeText(longest.time)} detail={dayName(longest.day, locale)} />
            )}
          </div>
        </div>
        <div className="w-[318px] shrink-0">
          <HeatMonth
            label={`${summary}, by day`}
            from={from}
            to={to}
            today={today}
            days={data.days}
            firstWeekday={firstWeekday(locale)}
            locale={locale}
            onOpen={openDay}
          />
        </div>
      </Tile>
    );
  }

  return (
    <Tile className="mb-4 p-4">
      <div className="mb-5 flex items-start justify-between gap-4">
        {figures}
        <div className="pt-1.5 text-right">{average}</div>
      </div>
      {period.scale === "day" && <Hours data={data} day={from} region={region} summary={summary} />}
      {period.scale === "week" && (
        <Bars
          label={`${summary}, by day`}
          bars={Array.from({ length: 7 }, (_, index) => {
            const day = from + index;
            const found = data.days.find((other) => other.day === day);
            return {
              key: day,
              label: day === today ? "Today" : weekdayName(day, locale),
              title: day === today ? "Today" : dayName(day, locale),
              time: found?.time ?? 0,
              detail: found?.app && `Mostly ${found.app}`,
              current: day === today,
            };
          })}
          onOpen={({ key }) => openDay(key)}
        />
      )}
      {period.scale === "year" && (
        <Bars
          label={`${summary}, by month`}
          bars={byMonth(from, data.days).map(({ day, time, days }) => ({
            key: day,
            label: monthName(day, locale, "short"),
            title: monthName(day, locale),
            time,
            detail: days > 0 ? `${timeText(time / days)} on a day of use` : null,
            current: spanOf({ scale: "month", at: today })[0] === day,
            future: day > today,
          }))}
          onOpen={({ key }) => onOpen({ scale: "month", at: Math.min(spanOf({ scale: "month", at: key })[1], today) })}
        />
      )}
    </Tile>
  );
}

function Figure({ label, value, detail }: { label: string; value: string; detail?: string }) {
  return (
    <div>
      <div className="text-ink-muted text-[11px]">{label}</div>
      <div className="text-[15px] font-semibold tabular-nums">{value}</div>
      {detail && <div className="text-ink-muted text-[11px]">{detail}</div>}
    </div>
  );
}

const HOUR = 3_600_000;

interface HoursProps {
  data: ScreenTime;
  day: number;
  region: ClockFormat | null;
  summary: string;
}

function Hours({ data, day, region, summary }: HoursProps) {
  const time = (hour: number) => formatTime(new Date(2000, 0, 1, hour), region);
  const now = day === data.today ? Math.floor(data.minute / 60) : null;
  return (
    <Bars
      label={`${summary}, by the hour`}
      most={HOUR}
      bars={data.hours.map((hour, index) => ({
        key: index,
        label: index % 6 === 0 ? time(index) : "",
        title: `${time(index)} – ${time((index + 1) % 24)}`,
        // An hour that comes twice when the clocks change has more than one.
        time: Math.min(hour.time, HOUR),
        detail: hour.app && `Mostly ${hour.app}`,
        current: index === now,
        future: now !== null && index > now,
      }))}
    />
  );
}

interface FooterProps {
  on: boolean;
  /** How long it is kept, in words. */
  keep: string;
  onStop: () => void;
  onDelete: () => void;
}

function Footer({ on, keep, onStop, onDelete }: FooterProps) {
  const [asking, setAsking] = useState(false);
  /** The button that asked gets the keyboard back. */
  const answered = useRef(false);
  const answer = () => {
    answered.current = true;
    setAsking(false);
  };
  return (
    <div
      className="flex min-h-8 items-center justify-between gap-4 px-1"
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !asking) return;
        event.stopPropagation(); // It would close the hub.
        answer();
      }}
    >
      <p className="text-ink-muted text-[11px]">
        {asking ? "Every day that was counted will be gone for good." : `Kept for ${keep}, encrypted, on this computer only.`}
      </p>
      <div className="flex shrink-0 gap-2">
        {asking ? (
          <>
            <HubButton autoFocus onClick={answer}>
              Cancel
            </HubButton>
            <HubButton
              primary
              onClick={() => {
                answer();
                onDelete();
              }}
            >
              Delete everything
            </HubButton>
          </>
        ) : (
          <>
            {on && <HubButton onClick={onStop}>Stop counting</HubButton>}
            <HubButton icon={Trash2} autoFocus={answered.current} onClick={() => setAsking(true)}>
              Delete…
            </HubButton>
          </>
        )}
      </div>
    </div>
  );
}
