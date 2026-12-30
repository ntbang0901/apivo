import {
  Activity,
  Bot,
  FolderKey,
  KeyRound,
  KeySquare,
  type LucideIcon,
  MonitorSmartphone,
  ScrollText,
  Server,
  UserRound,
  Users,
} from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { openSettings } from '@/state/settingsPage';
import type { TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { Account } from './Account';
import { Audit } from './Audit';
import { Devices } from './Devices';
import { Keys } from './Keys';
import { Members } from './Members';
import { Overview } from './Overview';
import { Answer } from './Parts';
import { useRemote, useServers } from './remote';
import { Services } from './Services';
import styles from './server.module.css';
import { Workspaces } from './Workspaces';
import { roleName } from './words';

export type SectionId =
  | 'overview'
  | 'members'
  | 'workspaces'
  | 'account'
  | 'devices'
  | 'keys'
  | 'teamKeys'
  | 'services'
  | 'audit';

interface Section {
  id: SectionId;
  title: () => string;
  icon: LucideIcon;
  /** Only for someone who looks after the server. The server itself refuses everyone else. */
  managing?: boolean;
}

const SECTIONS: Section[] = [
  { id: 'overview', title: () => t('Overview'), icon: Activity, managing: true },
  { id: 'members', title: () => t('Members'), icon: Users, managing: true },
  { id: 'workspaces', title: () => t('Workspace access'), icon: FolderKey, managing: true },
  { id: 'account', title: () => t('My account'), icon: UserRound },
  { id: 'devices', title: () => t('Devices'), icon: MonitorSmartphone },
  { id: 'keys', title: () => t('API keys'), icon: KeyRound },
  { id: 'teamKeys', title: () => t('Team keys'), icon: KeySquare, managing: true },
  { id: 'services', title: () => t('Service accounts'), icon: Bot, managing: true },
  { id: 'audit', title: () => t('Audit log'), icon: ScrollText, managing: true },
];

export function ServerTab({ tab }: { tab: TabData }) {
  const servers = useServers();
  if (!servers) return null;
  const server = servers.find((one) => one.id === tab.id);
  if (!server?.account) {
    return (
      <EmptyState
        icon={Server}
        title={server ? t('You are signed out of this server') : t('This server was removed')}
        actions={
          <Button variant="primary" onClick={() => openSettings('server')}>
            {t('Open server settings')}
          </Button>
        }
      >
        {server ? server.address : null}
      </EmptyState>
    );
  }
  // A new sign-in starts the tab over: it may be another person.
  return (
    <Signed
      key={`${server.id}/${server.account.id}`}
      id={server.id}
      name={server.name}
      address={server.address}
    />
  );
}

function Signed({ id, name, address }: { id: string; name: string; address: string }) {
  const account = useRemote(id, () => call('remote.account', { server: id }));
  const [chosen, choose] = useMemory<SectionId | null>(`server.section.${id}`, null);
  return (
    <div className={styles.tab}>
      <header className={styles.head}>
        <h1>{name}</h1>
        <span className={styles.dim}>{address}</span>
        {account.data && (
          <span className={styles.dim}>
            {account.data.name} · {roleName(account.data.role)}
          </span>
        )}
      </header>
      <Answer from={account}>
        {({ manages }) => {
          const sections = SECTIONS.filter((section) => manages || !section.managing);
          const current = sections.find((section) => section.id === chosen) ?? sections[0];
          const shown = current?.id ?? 'account';
          return (
            <div className={styles.body}>
              <nav className={styles.nav} aria-label={t('Server sections')}>
                {sections.map(({ id: own, title, icon: Icon }) => (
                  <button
                    key={own}
                    type="button"
                    aria-current={own === shown ? 'page' : undefined}
                    onClick={() => choose(own)}
                  >
                    <Icon size={15} aria-hidden />
                    {title()}
                  </button>
                ))}
              </nav>
              <section className={styles.page} aria-label={current?.title()}>
                {shown === 'overview' && <Overview server={id} go={choose} />}
                {shown === 'members' && <Members server={id} />}
                {shown === 'workspaces' && <Workspaces server={id} />}
                {shown === 'account' && account.data && (
                  <Account
                    server={id}
                    name={name}
                    account={account.data}
                    changed={account.reload}
                  />
                )}
                {shown === 'devices' && <Devices server={id} />}
                {shown === 'keys' && <Keys key="mine" server={id} team={false} />}
                {shown === 'teamKeys' && <Keys key="team" server={id} team />}
                {shown === 'services' && <Services server={id} />}
                {shown === 'audit' && <Audit server={id} />}
              </section>
            </div>
          );
        }}
      </Answer>
    </div>
  );
}

export function ServerLabel({ tab }: { tab: TabData }) {
  const name = useServers()?.find((one) => one.id === tab.id)?.name;
  return (
    <>
      <Server size={14} aria-hidden />
      <span>{name ?? t('Server')}</span>
    </>
  );
}
