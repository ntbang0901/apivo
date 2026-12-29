import { t } from '@/i18n';

const STEPS: [unit: Intl.RelativeTimeFormatUnit, ms: number][] = [
  ['year', 365 * 86_400_000],
  ['month', 30 * 86_400_000],
  ['week', 7 * 86_400_000],
  ['day', 86_400_000],
  ['hour', 3_600_000],
  ['minute', 60_000],
];

/** For example "2 hours ago". */
export function ago(at: number, now = Date.now()): string {
  const passed = now - at;
  const step = STEPS.find(([, ms]) => passed >= ms);
  if (!step) return t('just now');
  const words = new Intl.RelativeTimeFormat(document.documentElement.lang, { numeric: 'auto' });
  return words.format(-Math.floor(passed / step[1]), step[0]);
}
