/** The first day of the week where the user lives, from 0 for Sunday. */
export function firstWeekday(locale: string | undefined): number {
  try {
    const info = new Intl.Locale(locale ?? navigator.language) as Intl.Locale & {
      getWeekInfo?: () => { firstDay: number };
      /** What older versions call it. */
      weekInfo?: { firstDay: number };
    };
    return ((info.getWeekInfo?.() ?? info.weekInfo)?.firstDay ?? 1) % 7;
  } catch {
    return 1;
  }
}

/** Six whole weeks, so that the calendar keeps its height. */
export function monthDays(year: number, month: number, firstDay: number): Date[] {
  const before = (new Date(year, month, 1).getDay() - firstDay + 7) % 7;
  return Array.from({ length: 42 }, (_, index) => new Date(year, month, 1 - before + index));
}

export const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();

/** Such as "2 h 5 min". */
export function formatDuration(seconds: number): string {
  const minutes = Math.round(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return [hours > 0 && `${hours} h`, (minutes % 60 > 0 || hours === 0) && `${minutes % 60} min`]
    .filter(Boolean)
    .join(" ");
}
