import {
  Activity,
  Bot,
  FolderKey,
  KeyRound,
  KeySquare,
  type LucideIcon,
  MonitorSmartphone,
  MoreHorizontal,
  ScrollText,
  UserRound,
  Users,
  Wrench,
} from 'lucide-react';
import { useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import styles from './server.module.css';

export type SectionId =
  | 'overview'
  | 'operations'
  | 'members'
  | 'workspaces'
  | 'account'
  | 'devices'
  | 'keys'
  | 'teamKeys'
  | 'services'
  | 'audit';

export interface Section {
  id: SectionId;
  title: () => string;
  icon: LucideIcon;
  /** Only for someone who looks after the server. The server itself refuses everyone else. */
  managing?: boolean;
  /** Only for the server's owner. */
  owner?: boolean;
}

export const SECTIONS: Section[] = [
  { id: 'overview', title: () => t('Overview'), icon: Activity, managing: true },
  { id: 'operations', title: () => t('Operations'), icon: Wrench, owner: true },
  { id: 'members', title: () => t('Members'), icon: Users, managing: true },
  { id: 'workspaces', title: () => t('Workspace access'), icon: FolderKey, managing: true },
  { id: 'account', title: () => t('My account'), icon: UserRound },
  { id: 'devices', title: () => t('Devices'), icon: MonitorSmartphone },
  { id: 'keys', title: () => t('API keys'), icon: KeyRound },
  { id: 'teamKeys', title: () => t('Team keys'), icon: KeySquare, managing: true },
  { id: 'services', title: () => t('Service accounts'), icon: Bot, managing: true },
  { id: 'audit', title: () => t('Audit log'), icon: ScrollText, managing: true },
];

/** This many still fit side by side in the narrowest tab. */
const FIT = 3;

/** The list of pages: beside the page, or above it in a narrow tab, where a menu holds them all too. */
export function Nav({
  sections,
  shown,
  go,
}: {
  sections: Section[];
  shown: SectionId;
  go: (section: SectionId) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page may be out of sight in a row
  useEffect(() => {
    if (!list.current) return;
    const reveal = () =>
      list.current
        ?.querySelector('[aria-current]')
        ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    // Calls back at once, then whenever the row gets narrower or turns into a column.
    const sized = new ResizeObserver(reveal);
    sized.observe(list.current);
    return () => sized.disconnect();
  }, [shown]);
  return (
    <nav className={styles.nav} aria-label={t('Server sections')}>
      <div ref={list} className={styles.entries}>
        {sections.map(({ id, title, icon: Icon }) => (
          <button
            key={id}
            type="button"
            aria-current={id === shown ? 'page' : undefined}
            onClick={() => go(id)}
          >
            <Icon size={15} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
            {title()}
          </button>
        ))}
      </div>
      {sections.length > FIT && (
        <div className={styles.every}>
          <Menu
            align="end"
            items={sections.map(({ id, title, icon }) => ({
              label: title(),
              icon,
              checked: id === shown,
              onSelect: () => go(id),
            }))}
          >
            <IconButton size="sm" icon={MoreHorizontal} label={t('More sections')} />
          </Menu>
        </div>
      )}
    </nav>
  );
}
