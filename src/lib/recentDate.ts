/**
 * When a repository was opened last, for the start page: «Today · 09:41», «Yesterday · 18:02», and the date for the
 * days before («28 Oct 2026»). The days are those of the calendar of the user, not periods of 24 hours.
 */
export function whenOpened(at: number, now: number, words: { today: string; yesterday: string }, locale?: string): string {
  const when = new Date(at);
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(new Date(now)) - midnight(when)) / 86_400_000);
  if (days === 0 || days === 1) {
    const time = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }).format(when);
    return `${days === 0 ? words.today : words.yesterday} · ${time}`;
  }
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }).format(when);
}
