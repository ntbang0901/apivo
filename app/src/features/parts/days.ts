import { useEffect, useState } from 'react';
import { formatDate, t } from '@/i18n';

function startOfDay(at: number): number {
  const day = new Date(at);
  return day.setHours(0, 0, 0, 0);
}

function startOfNextDay(at: number): number {
  const day = new Date(at);
  day.setHours(0, 0, 0, 0);
  return day.setDate(day.getDate() + 1);
}

/**
 * Calendar days, so 23:59 the day before is still yesterday. Rounded because daylight saving days differ in
 * length.
 */
const daysAgo = (at: number, now: number) =>
  Math.round((startOfDay(now) - startOfDay(at)) / 86_400_000);

/** The time span of the day containing `at`, from its start to before the next day. */
export const dayAround = (at: number): [from: number, to: number] => [
  startOfDay(at),
  startOfNextDay(at),
];

const dateOf = (at: number, now: number) =>
  formatDate(at, {
    day: 'numeric',
    month: 'long',
    ...(new Date(at).getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' }),
  });

/** Today, yesterday, a weekday within the last week, further back the date. */
export function dayTitle(at: number, now: number): string {
  const days = daysAgo(at, now);
  if (days === 0) return t('Today');
  if (days === 1) return t('Yesterday');
  if (days > 1 && days < 7) return formatDate(at, { weekday: 'long' });
  return dateOf(at, now);
}

export const timeOf = (at: number): string =>
  formatDate(at, { hour: '2-digit', minute: '2-digit' });

/** With seconds, or milliseconds, to tell apart sends close together. */
export const secondOf = (at: number, isExact = false): string =>
  formatDate(at, {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    ...(isExact && { fractionalSecondDigits: 3 }),
  });

/** Fits inside a sentence: `14:05 yesterday`. */
export function momentOf(at: number, now: number, time = timeOf(at)): string {
  const days = daysAgo(at, now);
  if (days === 0) return t('{time} today', { time });
  if (days === 1) return t('{time} yesterday', { time });
  const day = days > 1 && days < 7 ? formatDate(at, { weekday: 'long' }) : dateOf(at, now);
  return t('{time} on {day}', { time, day });
}

/** The current moment, changing at midnight so "Today" does not become wrong overnight. */
export function useToday(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    // After sleep, timers can be late, so it checks again when returning to the window.
    const check = () => setNow((then) => (daysAgo(then, Date.now()) === 0 ? then : Date.now()));
    const timer = setTimeout(check, startOfNextDay(now) - Date.now() + 1000);
    window.addEventListener('focus', check);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('focus', check);
    };
  }, [now]);
  return now;
}
