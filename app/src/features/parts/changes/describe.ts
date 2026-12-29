import {
  ArrowRightLeft,
  CircleDot,
  FolderDown,
  type LucideIcon,
  Pencil,
  Plus,
  Bot,
  RefreshCw,
  RotateCcw,
  Trash2,
  TriangleAlert,
} from 'lucide-react';
import type {
  ChangeAction,
  GrpcDefinition,
  GrpcOptions,
  HistoryAction,
  MockMatch,
  PartChange,
  SocketConnection,
} from '@/engine/api';
import { settingTitle } from '@/features/parts/sendSettings';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';
import { nodeOf } from '@/state/tree';

const CONNECTION: Record<keyof SocketConnection, () => string> = {
  protocols: () => 'Subprotocol',
  reconnectAttempts: () => t('Reconnect attempts after a drop'),
  reconnectIntervalMs: () => t('Delay between attempts'),
  maxMessageMb: () => t('Largest message size'),
};

const MATCHING: Record<keyof MockMatch, () => string> = {
  body: () => t('Compare the whole body'),
  headers: () => t('Also compare these headers'),
  loose: () => t('Accept slightly mistyped paths'),
};

const DEFINITION: Record<keyof GrpcDefinition, () => string> = {
  reflection: () => t('Server reflection'),
  files: () => t('.proto files'),
  importPaths: () => t('Import paths'),
};

const CALLING: Record<keyof GrpcOptions, () => string> = {
  deadlineMs: () => t('Deadline'),
  serverName: () => t('Server name in the certificate'),
  showDefaults: () => t('Show fields with default values'),
  maxMessageMb: () => t('Largest received message'),
};

/** Keys the app does not know are kept as they are. */
const own = (names: Partial<Record<string, () => string>>, name: string): string =>
  names[name]?.() ?? name;

/** A child's name as the user sees it, or `null` when saying it adds nothing. */
export function nameIn(part: string, name: string): string | null {
  switch (part) {
    case 'settings':
      return settingTitle(name) ?? name;
    case 'scripts':
      return name === 'beforeRequest' ? t('Pre-request') : t('Post-response');
    case 'environments':
      return nodeOf(name)?.name ?? null;
    case 'connection':
      return own(CONNECTION, name);
    case 'match':
      return own(MATCHING, name);
    case 'definition':
      return own(DEFINITION, name);
    case 'options':
      return own(CALLING, name);
    case 'grpc':
    case 'link':
    case 'address':
      return null;
    default:
      return name;
  }
}

/** "Headers: added X-Trace", "Body: changed 3 lines". */
export function describePart(change: PartChange): string {
  const { kind, lines } = change;
  const values = { part: partName(change.part) };
  if (lines) return t('{part}: {count} {count:line|lines} changed', { ...values, count: lines });
  // `text` is body or message text, a name that adds nothing.
  if (change.name === 'text') return t('{part}: content changed', values);
  const name = change.name && nameIn(change.part, change.name);
  if (name) {
    const named = { ...values, name };
    if (kind === 'added') return t('{part}: added {name}', named);
    if (kind === 'removed') return t('{part}: removed {name}', named);
    return t('{part}: changed {name}', named);
  }
  if (kind === 'added') return t('{part}: added', values);
  if (kind === 'removed') return t('{part}: removed', values);
  return t('{part}: changed', values);
}

export interface Look {
  icon: LucideIcon;
  label: () => string;
  tone: 'ok' | 'info' | 'error' | 'warn';
}

const added: Look = { icon: Plus, label: () => t('Added'), tone: 'ok' };
const changed: Look = { icon: Pencil, label: () => t('Changed'), tone: 'info' };
const removed: Look = { icon: Trash2, label: () => t('Deleted'), tone: 'error' };
const moved: Look = { icon: ArrowRightLeft, label: () => t('Moved'), tone: 'info' };

export const LOOKS: Record<ChangeAction | HistoryAction, Look> = {
  added,
  created: added,
  changed,
  edited: changed,
  removed,
  moved,
  conflict: { icon: TriangleAlert, label: () => t('Conflict'), tone: 'warn' },
  restored: { icon: RotateCcw, label: () => t('Restored'), tone: 'info' },
  imported: { icon: FolderDown, label: () => t('Imported'), tone: 'ok' },
  synced: { icon: RefreshCw, label: () => t('Synced from the server'), tone: 'info' },
  agent: { icon: Bot, label: () => t('Changed by an agent'), tone: 'info' },
  baseline: { icon: CircleDot, label: () => t('First copy'), tone: 'info' },
};
