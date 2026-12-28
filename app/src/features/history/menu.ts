import {
  FolderDown,
  FolderOpen,
  type LucideIcon,
  PanelRight,
  Pin,
  PinOff,
  RotateCw,
  Trash2,
} from 'lucide-react';
import type { HistoryEntry } from '@/engine/api';
import { t } from '@/i18n';
import { sendMenu } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { keepSends, removeSends } from './actions';
import { openEntry } from './open';
import { resend, useResending } from './resend';
import { askAndSave } from './SaveSends';

export interface Work {
  label: string;
  icon: LucideIcon;
  disabled?: boolean;
  onSelect: () => void;
}

/** Những việc làm được với một hay nhiều lần gửi. */
export function worksFor(entries: HistoryEntry[]) {
  const ids = entries.map(({ id }) => id);
  const kept = entries.every((entry) => entry.kept);
  return {
    resend: {
      label: t('Send again'),
      icon: RotateCw,
      // Mỗi lúc chỉ có một loạt gửi lại.
      disabled: useResending.getState().now !== null,
      onSelect: () => void resend(ids),
    },
    save: {
      label: t('Save to collection…'),
      icon: FolderDown,
      onSelect: () => void askAndSave(ids),
    },
    keep: {
      label: kept ? t('Unpin') : t('Pin'),
      icon: kept ? PinOff : Pin,
      onSelect: () => void keepSends(ids, !kept),
    },
    remove: { label: t('Delete'), icon: Trash2, onSelect: () => void removeSends(ids) },
  } satisfies Record<string, Work>;
}

export function menuFor(entries: HistoryEntry[]): MenuEntry[] {
  const [first] = entries;
  if (!first) return [];
  const { resend, save, keep, remove } = worksFor(entries);
  return [
    ...(entries.length === 1
      ? [
          { label: t('Open'), icon: FolderOpen, onSelect: () => void openEntry(first) },
          {
            label: t('Open to the side'),
            icon: PanelRight,
            onSelect: () => void openEntry(first, { beside: true }),
          },
        ]
      : []),
    resend,
    ...sendMenu(entries),
    '-',
    save,
    keep,
    '-',
    { ...remove, shortcut: 'Mod+Backspace', danger: true },
  ];
}
