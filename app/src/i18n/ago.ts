import { formatDate } from '.';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** "5 phút trước", "hôm qua", rồi tới ngày tháng khi đã lâu. */
export function formatAgo(at: number, now = Date.now()): string {
  const words = new Intl.RelativeTimeFormat(document.documentElement.lang || 'vi', {
    numeric: 'auto',
  });
  const past = Math.max(0, now - at);
  if (past < MINUTE) return words.format(0, 'second');
  if (past < HOUR) return words.format(-Math.floor(past / MINUTE), 'minute');
  const days = Math.round((startOfDay(now) - startOfDay(at)) / DAY);
  if (days === 0) return words.format(-Math.floor(past / HOUR), 'hour');
  return days < 7 ? words.format(-days, 'day') : formatDate(at, { dateStyle: 'medium' });
}

const startOfDay = (at: number) => new Date(at).setHours(0, 0, 0, 0);
