import type { TokenView } from '@/engine/api';
import { GRANTS } from '@/features/parts/oauth/kinds';
import { formatNumber, t } from '@/i18n';
import { nameOf, nodeOf } from '@/state/tree';
import type { Tone } from '@/ui/Labels';

const SECOND = 1_000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Below this much left the user should know. */
const SOON = 5 * MINUTE;

/** A duration rounded down, so it never promises more than there is. */
export function spell(time: number): string {
  if (time < MINUTE)
    return t('{count} {count:second|seconds}', { count: Math.floor(time / SECOND) });
  if (time < 2 * HOUR)
    return t('{count} {count:minute|minutes}', { count: Math.floor(time / MINUTE) });
  if (time < 2 * DAY) return t('{count} {count:hour|hours}', { count: Math.floor(time / HOUR) });
  return t('{count} {count:day|days}', { count: formatNumber(Math.floor(time / DAY)) });
}

/** How long the token stays usable, and how urgent that is. */
export function lifeOf(expiresAt: number | null, now: number): { text: string; tone: Tone } {
  if (expiresAt === null) return { text: t('Unknown expiry'), tone: 'plain' };
  const left = expiresAt - now;
  if (left <= 0) return { text: t('Expired'), tone: 'error' };
  return { text: t('{time} left', { time: spell(left) }), tone: left < SOON ? 'warn' : 'ok' };
}

export const grantName = (grant: string): string =>
  GRANTS.find(({ value }) => value === grant)?.label() ?? grant;

/** A name to tell one token from others of the same source. */
export const titleOf = ({ account, name, from }: TokenView): string =>
  account || name || (from.type === 'provider' ? from.host : sourceOf({ from }));

/** Where this token came from. */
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
