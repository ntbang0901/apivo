import { CloudUpload, Ellipsis, Pause, Play, RefreshCw, Unplug } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { HeldItem, LinkState, QuestionView, Shared, Sharing } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { openServer } from '@/features/parts/openServer';
import { openChangePassword } from '@/features/parts/PasswordDialog';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { openSettings } from '@/state/settingsPage';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { AccessField, accessLabel } from './AccessField';
import { Activity } from './Activity';
import { disconnect, setPaused, syncNow } from './actions';
import { openConnect, openSignIn } from './ConnectDialog';
import { Entry, Section, useListed } from './parts';
import { openQuestions } from './QuestionDialog';
import { openRemovals } from './RemovalDialog';
import { isLinked, refresh, useSync } from './state';
import styles from './sync.module.css';
import { fieldName, statusOf } from './words';

/** The Sync section of the sidebar. */
export function SyncView() {
  const { state, problem } = useSync();
  useEffect(() => void refresh(), []);
  const actions = isLinked(state) ? <LinkedMenu state={state} /> : undefined;
  return (
    <SidebarFrame title={t('Sync')} actions={actions}>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={() => void refresh()}>
              {t('Try again')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
      {state?.phase === 'off' && (
        <EmptyState
          icon={CloudUpload}
          title={t('Not connected to a server')}
          actions={
            <Button variant="primary" onClick={() => void openConnect()}>
              {t('Sync with a server…')}
            </Button>
          }
        >
          {t(
            'Connect this workspace to an {app} server to work with your team, or download a workspace your team already shares.',
          )}
        </EmptyState>
      )}
      {isLinked(state) && <Linked state={state} />}
    </SidebarFrame>
  );
}

function LinkedMenu({ state }: { state: LinkState }) {
  const server = state.phase === 'signedOut' ? null : state.server;
  return (
    <Menu
      items={[
        state.phase === 'paused'
          ? { label: t('Resume syncing'), icon: Play, onSelect: () => void setPaused(false) }
          : { label: t('Pause syncing'), icon: Pause, onSelect: () => void setPaused(true) },
        ...(server
          ? [
              { label: t('Manage server'), onSelect: () => openServer(server.id) },
              { label: t('Change password…'), onSelect: () => void openChangePassword(server) },
            ]
          : []),
        { label: t('Servers'), onSelect: () => openSettings('server') },
        '-',
        {
          label: t('Disconnect workspace…'),
          icon: Unplug,
          danger: true,
          onSelect: () => void disconnect(),
        },
      ]}
    >
      <IconButton label={t('More sync actions')} icon={Ellipsis} size="sm" />
    </Menu>
  );
}

function Linked({ state }: { state: LinkState }) {
  const { icon: Icon, text, alert, spinning } = statusOf(state);
  return (
    <div className={styles.panel}>
      <div className={styles.summary}>
        <Icon
          size={16}
          aria-hidden
          className={spinning ? styles.spin : alert ? styles.alert : ''}
        />
        <div className={styles.words}>
          <strong role="status">{text}</strong>
          {state.server && (
            <span className={styles.dim}>
              {t('{name} on {server}', {
                name: state.account ?? '',
                server: state.server.name,
              })}
            </span>
          )}
        </div>
      </div>
      <div className={styles.buttons}>
        <Button
          size="sm"
          variant="primary"
          icon={RefreshCw}
          busy={state.phase === 'working'}
          onClick={() => void syncNow()}
        >
          {t('Sync now')}
        </Button>
        {state.phase === 'paused' && (
          <Button size="sm" icon={Play} onClick={() => void setPaused(false)}>
            {t('Resume syncing')}
          </Button>
        )}
      </div>
      <Trouble state={state} />
      <Mode state={state} />
      <Access state={state} />
      <Questions state={state} />
      <Held state={state} />
      <Activity state={state} />
    </div>
  );
}

function Trouble({ state }: { state: LinkState }) {
  const { phase, why, message, server, account, branch } = state;
  const signIn = async () => {
    const found = (await call('remote.list')).find(({ id }) => id === server?.id);
    if (found) {
      const { id, address, pin } = found;
      await openSignIn({ server: id, address, pin, login: account ?? '' });
    }
  };
  return (
    <>
      {phase === 'signedOut' && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void signIn()}>
              {t('Sign in again')}
            </Button>
          }
        >
          {t("You've been signed out of this server. Everything on this machine is safe.")}
        </Banner>
      )}
      {why === 'removals' && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" variant="primary" onClick={() => void openRemovals()}>
              {t('Review')}
            </Button>
          }
        >
          {t(
            "{count} {count:item is|items are} missing and {count:wasn't|weren't} deleted in the app. Syncing is stopped until you decide what to do.",
            {
              count: state.removals.length,
            },
          )}
        </Banner>
      )}
      {why === 'gone' && (
        <Banner kind="error">
          {t(
            'This workspace was removed from the server, or you no longer have access. Your local files are safe.',
          )}
        </Banner>
      )}
      {(why === 'failed' || (phase === 'offline' && message)) && (
        <Banner kind={why === 'failed' ? 'error' : 'info'}>{sentenceCase(message ?? '')}</Banner>
      )}
      {branch && (
        <Banner kind="warn">
          {t(
            'You are on branch {now}, but the last sync was on {before}. Syncing now sends the differences between the two branches to your whole team.',
            { now: branch.current, before: branch.previous },
          )}
        </Banner>
      )}
    </>
  );
}

const sentenceCase = (text: string) => text.replace(/^./, (first) => first.toUpperCase());

function Mode({ state }: { state: LinkState }) {
  const change = async (mode: LinkState['mode']) => {
    const next = await attempt(t("Couldn't make the change"), () => call('sync.setMode', { mode }));
    if (next) useSync.setState({ state: next });
  };
  return (
    <div className={styles.mode}>
      <Segmented
        label={t('Sync mode')}
        value={state.mode}
        options={[
          { value: 'auto', label: t('Automatically') },
          { value: 'manual', label: t('Manually') },
        ]}
        onChange={(mode) => void change(mode)}
      />
      {state.git && state.mode === 'manual' && (
        <span className={styles.dim}>
          {t('This workspace is a Git repository, so changes are only sent when you sync.')}
        </span>
      )}
    </div>
  );
}

/** Read from the server, so hidden while it cannot be asked. */
function Access({ state }: { state: LinkState }) {
  const [shared, setShared] = useState<Shared | null>(null);
  const [busy, setBusy] = useState(false);
  // A read that began before a change can come back after it, with who could open it before.
  const changes = useRef(0);
  const reachable = state.phase !== 'offline' && state.phase !== 'signedOut' && !state.why;
  const server = state.server?.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the server and the sync say when to read again
  useEffect(() => {
    const here = whileHere();
    let stale = false;
    if (!reachable) {
      setShared(null);
      return;
    }
    const before = changes.current;
    const isLatest = () => !stale && here() && changes.current === before;
    call('sync.access')
      .then((found) => isLatest() && setShared(found))
      .catch(() => isLatest() && setShared(null));
    return () => {
      stale = true;
    };
  }, [server, reachable, state.syncedAt]);
  if (!shared) return null;
  if (!shared.canChange) {
    return <p className={styles.dim}>{`${t('Who can open it')}: ${accessLabel(shared.access)}`}</p>;
  }
  const change = async (access: Sharing) => {
    setBusy(true);
    const done = await attempt(t("Couldn't make the change"), () =>
      call('sync.setAccess', { access }),
    );
    changes.current += 1;
    if (done) setShared(done);
    setBusy(false);
  };
  return (
    <AccessField value={shared.access} disabled={busy} onChange={(next) => void change(next)} />
  );
}

const readQuestions = () => call('sync.questions', { reveal: false });

function Questions({ state }: { state: LinkState }) {
  const list = useListed<QuestionView>(state, readQuestions);
  if (!state.questions || !list.length) return null;
  return (
    <Section title={t('Conflicts')}>
      <ul className={styles.list}>
        {list.map(({ id, item, name, fields, by, at }) => (
          <li key={id}>
            <button type="button" className={styles.row} onClick={() => void openQuestions(item)}>
              <span className={styles.name}>{namedOr(name)}</span>
              <span className={styles.dim}>
                {[fields.map(fieldName).join(', '), by, formatAgo(at)].filter(Boolean).join(' · ')}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}

const REASONS: Record<HeldItem['reason'], () => string> = {
  broken: () => t('Invalid file. It syncs once fixed'),
  newer: () => t('Update the app to see this'),
  notTaken: () => t('No place for it in this workspace'),
  denied: () => t("You don't have edit access, so your change stays on this machine"),
  invalid: () => t('Rejected by the server: too large or contains a secret'),
  unreviewed: () => t('An agent wrote its script. Open it and approve the script to share it'),
};

const readHeld = () => call('sync.held');

function Held({ state }: { state: LinkState }) {
  const list = useListed<HeldItem>(state, readHeld);
  if (!state.held || !list.length) return null;
  return (
    <Section title={t('Waiting')}>
      <ul className={styles.list}>
        {list.map(({ id, name, reason }) => (
          <li key={`${id}-${reason}`}>
            <Entry item={id} title={namedOr(name)} detail={REASONS[reason]()} />
          </li>
        ))}
      </ul>
    </Section>
  );
}
