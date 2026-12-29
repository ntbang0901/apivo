import {
  CircleCheck,
  CircleDashed,
  CloudOff,
  KeyRound,
  type LucideIcon,
  Pause,
  RefreshCw,
  TriangleAlert,
} from 'lucide-react';
import type { Kind, LinkState } from '@/engine/api';
import { kindName } from '@/features/parts/kindName';
import { formatDate, t } from '@/i18n';
import { partName } from '@/shell/partNames';

export interface StatusWords {
  icon: LucideIcon;
  text: string;
  /** Needs the user's attention. */
  alert?: boolean;
  spinning?: boolean;
}

/** The kind of thing sync mentions: besides tree kinds there are monitors and shared files. */
export function partKind(kind: string): string {
  if (kind === 'monitor') return 'Monitor';
  if (kind === 'file') return 'File';
  return kindName(kind as Kind);
}

/** Keys of monitors, shared files and `s1post.yaml`, with the files that go with a mock. */
const BESIDE_PARTS: Record<string, () => string> = {
  text: () => t('Content'),
  data: () => t('Content'),
  tooLarge: () => t('Content'),
  files: () => t('Code and data'),
  targets: () => t('Targets'),
  known: () => t('Selected requests'),
  schedule: () => t('Schedule'),
  run: () => t('Run configurations'),
  send: () => t('Sending'),
  alert: () => t('Notifications'),
  headerPresets: () => t('Header presets'),
};

/** The name of a clashing field, as users see it in the editor. */
export const fieldName = (key: string): string => BESIDE_PARTS[key]?.() ?? partName(key);

const time = (at: number) => {
  const today = new Date(at).toDateString() === new Date().toDateString();
  return formatDate(
    at,
    today ? { hour: 'numeric', minute: '2-digit' } : { day: '2-digit', month: '2-digit' },
  );
};

const unsent = (count: number) => t('{count} unsent {count:change|changes}', { count });

/** One line saying where sync stands, for the status bar and the Sync section header. */
export function statusOf(state: LinkState): StatusWords {
  const { phase, pending, questions, why, held, syncedAt } = state;
  if (phase === 'stopped' && why === 'removals') {
    const count = state.removals.length;
    return {
      icon: TriangleAlert,
      text: t('{count} missing {count:item|items}', { count }),
      alert: true,
    };
  }
  if (questions > 0) {
    return {
      icon: TriangleAlert,
      text: t('{count} {count:conflict|conflicts}', { count: questions }),
      alert: true,
    };
  }
  if (phase === 'signedOut') return { icon: KeyRound, text: t('Signed out'), alert: true };
  if (phase === 'stopped') {
    const text = why === 'gone' ? t('Workspace not on server') : t('Sync stopped');
    return { icon: TriangleAlert, text, alert: true };
  }
  if (phase === 'offline') {
    const text = pending > 0 ? `${t('Offline')}, ${unsent(pending)}` : t('Offline');
    return { icon: CloudOff, text };
  }
  if (phase === 'paused') return { icon: Pause, text: t('Sync paused') };
  if (phase === 'working') {
    const text =
      pending > 0 ? t('Sending {count} {count:change|changes}', { count: pending }) : t('Syncing');
    return { icon: RefreshCw, text, spinning: true };
  }
  if (pending > 0)
    return { icon: CircleDashed, text: unsent(pending).replace(/^./, (c) => c.toUpperCase()) };
  // While things remain unmerged or unsent it does not simply say "synced".
  if (syncedAt && held > 0) {
    const values = { time: time(syncedAt), count: held };
    return { icon: CircleDashed, text: t('Synced {time}, {count} waiting', values) };
  }
  const text = syncedAt ? t('Synced {time}', { time: time(syncedAt) }) : t('Not synced yet');
  return { icon: syncedAt ? CircleCheck : CircleDashed, text };
}
