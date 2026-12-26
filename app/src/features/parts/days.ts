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

/** Số ngày trên lịch, nên 23:59 hôm trước vẫn là hôm qua. Làm tròn vì ngày đổi giờ mùa hè dài khác. */
const daysAgo = (at: number, now: number) =>
  Math.round((startOfDay(now) - startOfDay(at)) / 86_400_000);

/** Khoảng thời gian của ngày chứa `at`, tính từ đầu ngày tới trước đầu ngày sau. */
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

/** Hôm nay, hôm qua, thứ trong tuần vừa rồi, xa hơn nữa thì ghi ngày. */
export function dayTitle(at: number, now: number): string {
  const days = daysAgo(at, now);
  if (days === 0) return t('Hôm nay');
  if (days === 1) return t('Hôm qua');
  if (days > 1 && days < 7) return formatDate(at, { weekday: 'long' });
  return dateOf(at, now);
}

export const timeOf = (at: number): string =>
  formatDate(at, { hour: '2-digit', minute: '2-digit' });

/** Có cả giây, hoặc cả mili giây, để phân biệt những lần gửi sát nhau. */
export const secondOf = (at: number, isExact = false): string =>
  formatDate(at, {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    ...(isExact && { fractionalSecondDigits: 3 }),
  });

/** Đặt giữa câu được: `14:05 hôm qua`. */
export function momentOf(at: number, now: number, time = timeOf(at)): string {
  const days = daysAgo(at, now);
  if (days === 0) return t('{time} hôm nay', { time });
  if (days === 1) return t('{time} hôm qua', { time });
  const day = days > 1 && days < 7 ? formatDate(at, { weekday: 'long' }) : dateOf(at, now);
  return t('{time} ngày {day}', { time, day });
}

/** Thời điểm hiện tại, đổi khi sang ngày mới để "Hôm nay" không thành nói sai qua đêm. */
export function useToday(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    // Máy ngủ dậy thì hẹn giờ có thể trễ, nên khi quay lại cửa sổ cũng xem lại.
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
