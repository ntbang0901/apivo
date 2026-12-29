import { formatNumber } from '@/i18n';

/**
 * How long it has waited, shown on the counting button: `3.4 s`, `27 s`, `1:05`. Past 10 seconds tenths only
 * add noise.
 */
export function elapsed(ms: number): string {
  const seconds = Math.max(0, ms) / 1000;
  if (seconds < 9.95) return `${formatNumber(seconds, 1, 1)} s`;
  const whole = Math.floor(seconds);
  if (whole < 60) return `${Math.max(10, whole)} s`;
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}
