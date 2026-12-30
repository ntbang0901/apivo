import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';

export function roleName(role: string): string {
  if (role === 'owner') return t('Owner');
  if (role === 'teamManager') return t('Team manager');
  if (role === 'admin') return t('Admin');
  if (role === 'developer') return t('Developer');
  if (role === 'editor') return t('Editor§role');
  if (role === 'viewer') return t('Viewer');
  return t('No role');
}

export const dateOf = (at: number) => formatDate(at, { dateStyle: 'medium' });

export const momentOf = (at: number) => formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

/** The day in this machine's time, as a date field writes it. */
export const dayOf = (at: number) => new Date(at).toLocaleDateString('en-CA');

/** How long ago, standing on its own in a cell. */
export const agoOr = (at: number | null, never: string) =>
  at === null ? never : formatAgo(at).replace(/^\p{Ll}/u, (first) => first.toLocaleUpperCase());

/** When a person was last there, inside a sentence. */
export function seenWords(at: number | null): string {
  if (at === null) return t('Never seen');
  if (Date.now() - at < 60_000) return t('Seen just now');
  return t('Seen {when}', { when: formatAgo(at) });
}

/** "3 days 4 hours", for how long a server has been up. */
export function spanOf(milliseconds: number): string {
  const minutes = Math.floor(milliseconds / 60_000);
  const hours = Math.floor(minutes / 60);
  const days = Math.floor(hours / 24);
  if (days > 0) {
    return t('{days} {days:day|days} {hours} {hours:hour|hours}', { days, hours: hours % 24 });
  }
  if (hours > 0) {
    return t('{hours} {hours:hour|hours} {minutes} {minutes:minute|minutes}', {
      hours,
      minutes: minutes % 60,
    });
  }
  if (minutes === 0) return t('Under a minute');
  return t('{minutes} {minutes:minute|minutes}', { minutes });
}
