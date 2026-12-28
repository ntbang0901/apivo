import type { TokenView } from '@/engine/api';
import { GRANTS } from '@/features/parts/oauth/kinds';
import { formatNumber, t } from '@/i18n';
import { nameOf, nodeOf } from '@/state/tree';
import type { Tone } from '@/ui/Labels';

const SECOND = 1_000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Còn ít hơn chừng này thì người dùng nên biết. */
const SOON = 5 * MINUTE;

/** Khoảng thời gian làm tròn xuống, để không bao giờ hứa nhiều hơn thật. */
export function spell(time: number): string {
  if (time < MINUTE)
    return t('{count} {count:second|seconds}', { count: Math.floor(time / SECOND) });
  if (time < 2 * HOUR)
    return t('{count} {count:minute|minutes}', { count: Math.floor(time / MINUTE) });
  if (time < 2 * DAY) return t('{count} {count:hour|hours}', { count: Math.floor(time / HOUR) });
  return t('{count} {count:day|days}', { count: formatNumber(Math.floor(time / DAY)) });
}

/** Token còn dùng được bao lâu, và mức cần chú ý. */
export function lifeOf(expiresAt: number | null, now: number): { text: string; tone: Tone } {
  if (expiresAt === null) return { text: t('Unknown expiry'), tone: 'plain' };
  const left = expiresAt - now;
  if (left <= 0) return { text: t('Expired'), tone: 'error' };
  return { text: t('{time} left', { time: spell(left) }), tone: left < SOON ? 'warn' : 'ok' };
}

export const grantName = (grant: string): string =>
  GRANTS.find(({ value }) => value === grant)?.label() ?? grant;

/** Tên để nhận ra một token giữa nhiều token cùng nguồn. */
export const titleOf = ({ account, name, from }: TokenView): string =>
  account || name || (from.type === 'provider' ? from.host : sourceOf({ from }));

/** Token này từ đâu ra. */
export function sourceOf({ from }: Pick<TokenView, 'from'>): string {
  switch (from.type) {
    case 'provider':
      return from.host ? `${grantName(from.grant)} · ${from.host}` : grantName(from.grant);
    case 'request': {
      const node = nodeOf(from.request);
      return node
        ? t('From request “{name}”', { name: nameOf(node) })
        : t('From a deleted request');
    }
    case 'aws':
      return `AWS SSO · ${from.host}`;
    case 'unknown':
      return t('Unknown source');
  }
}
