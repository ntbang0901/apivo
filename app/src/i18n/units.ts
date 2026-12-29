import { formatNumber, t } from './index';

const UNITS = ['B', 'KB', 'MB', 'GB'];

/** Three significant figures are enough to compare two sends. */
function short(value: number): string {
  return formatNumber(value, value < 10 ? 2 : value < 100 ? 1 : 0);
}

export function formatBytes(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${unit ? short(value) : formatNumber(value, 0)} ${UNITS[unit]}`;
}

export function formatMs(ms: number): string {
  if (ms < 1) return `${formatNumber(ms, 2)} ms`;
  if (ms < 1000) return `${formatNumber(ms, ms < 10 ? 1 : 0)} ms`;
  if (ms < 60_000) return `${short(ms / 1000)} s`;
  const minutes = Math.floor(ms / 60_000);
  return t('{minutes} min {seconds} s', {
    minutes,
    seconds: formatNumber((ms % 60_000) / 1000, 0),
  });
}
