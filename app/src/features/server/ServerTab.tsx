import { Server } from 'lucide-react';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { useHeldScroll } from '@/state/held';
import { useMemory } from '@/state/memory';
import { openSettings } from '@/state/settingsPage';
import type { TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { Account } from './Account';
import { Audit } from './Audit';
import { Devices } from './Devices';
import { holdStill } from './holdStill';
import { Keys } from './Keys';
import { keepFocus } from './keepFocus';
import { expiresSoon } from './keyWords';
import { Members } from './Members';
import { Overview } from './Overview';
import { Answer } from './Parts';
import { SignedAs, useRemote, useServers } from './remote';
import { Nav, SECTIONS, type SectionId } from './Sections';
import { Services } from './Services';
import styles from './server.module.css';
import { Operations } from './upkeep/Operations';
import { Reminder } from './upkeep/Reminder';
import { Workspaces } from './Workspaces';
import { roleName } from './words';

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
    <SignedAs key={`${server.id}/${server.account.id}`} value={server.account.id}>
      <Signed id={server.id} name={server.name} address={server.address} />
    </SignedAs>
  );
}

function Signed({ id, name, address }: { id: string; name: string; address: string }) {
  const account = useRemote(`${id}/account`, () => call('remote.account', { server: id }));
  const mine = useRemote(`${id}/keys`, () => call('remote.keys', { server: id, team: false }));
  const [chosen, choose] = useMemory<SectionId | null>(`server.section.${id}`, null);
  const now = useToday();
  const manages = account.data?.manages ?? false;
  const owner = account.data?.role === 'owner';
  const upkeep = useRemote(`${id}/upkeep/${owner}`, () =>
    owner ? call('remote.upkeep', { server: id }) : Promise.resolve(null),
  );
  const sections = SECTIONS.filter(
    (section) => (manages || !section.managing) && (owner || !section.owner),
  );
  const current = sections.find((section) => section.id === chosen) ?? sections[0];
  const shown = current?.id ?? 'account';
  const scroll = useHeldScroll(shown);
  const soon = (mine.data ?? []).filter((key) => expiresSoon(key, now));
  const go = (section: SectionId) => {
    choose(section);
    // A key may have been rotated or revoked on the page being left.
    void mine.reload();
  };
  return (
    <div ref={keepFocus} className={styles.tab}>
      <header className={styles.head}>
        <h1>{name}</h1>
        <span className={`${styles.dim} selectable`}>{address}</span>
        {account.data && (
          <span className={styles.dim}>
            {account.data.name} · {roleName(account.data.role)}
          </span>
        )}
      </header>
      <Answer from={account}>
        {(person) =>
          // The lines about keys and backups sit above everything, so nothing is drawn until they
          // are known.
          (!mine.data && !mine.problem) || (upkeep.data === undefined && !upkeep.problem) ? (
            <Skeleton />
          ) : (
            <>
              {soon.length > 0 && (
                <Banner
                  kind="warn"
                  actions={
                    <Button
                      size="sm"
                      // Its room stays, so the line is as tall on the page it leads to.
                      style={{ visibility: shown === 'keys' ? 'hidden' : undefined }}
                      onClick={() => go('keys')}
                    >
                      {t('Show keys')}
                    </Button>
                  }
                >
                  {t(
                    '{names} {count:expires|expire} within 7 days. Rotate to keep pipelines running.',
                    { names: soon.map((key) => key.name).join(', '), count: soon.length },
                  )}
                </Banner>
              )}
              <Reminder
                server={id}
                status={upkeep.data}
                lowDisk={owner && person.lowDisk}
                changed={upkeep.reload}
              />
              <div ref={holdStill} className={styles.body}>
                <Nav sections={sections} shown={shown} go={go} />
                <section
                  key={shown}
                  ref={scroll}
                  className={styles.page}
                  aria-label={current?.title()}
                  data-inset
                >
                  {shown === 'overview' && (
                    <Overview server={id} own={soon.length} upkeep={upkeep} go={go} />
                  )}
                  {shown === 'operations' && <Operations server={id} upkeep={upkeep} />}
                  {shown === 'members' && <Members server={id} />}
                  {shown === 'workspaces' && <Workspaces server={id} />}
                  {shown === 'account' && (
                    <Account server={id} name={name} account={person} changed={account.reload} />
                  )}
                  {shown === 'devices' && <Devices server={id} />}
                  {shown === 'keys' && <Keys server={id} team={false} changed={mine.reload} />}
                  {shown === 'teamKeys' && <Keys server={id} team changed={mine.reload} />}
                  {shown === 'services' && <Services server={id} />}
                  {shown === 'audit' && <Audit server={id} />}
                </section>
              </div>
            </>
          )
        }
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
