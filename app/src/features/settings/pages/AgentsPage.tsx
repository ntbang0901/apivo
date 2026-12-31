import { Copy, Lock, ScrollText, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { COMMAND } from '@/brand/name';
import type { AgentConnectionView, AgentReachView, AgentStatus } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { changeSettings, useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Skeleton } from '@/ui/Skeleton';
import { NumberField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { review } from '../../parts/AgentReview';
import { useAgents } from '../../parts/agentState';
import { agentCommands } from '../agentCommands';
import { titleOf } from '../catalog';
import { check, useCommandLine } from '../commandLine';
import { FlagLine, Group, Line } from '../Line';
import { useTypedNumber } from '../useTypedNumber';
import { CommandActions, CommandFix, describe } from './commandLineParts';
import styles from './pages.module.css';

interface Lists {
  status: AgentStatus;
  connections: AgentConnectionView[];
  reaches: AgentReachView[];
}

interface Loaded {
  lists: Lists | null;
  problem: string | null;
}

function useLists(): [Loaded, () => void] {
  const [loaded, setLoaded] = useState<Loaded>({ lists: null, problem: null });
  const latest = useRef(0);
  const read = useCallback(() => {
    const isHere = whileHere();
    latest.current += 1;
    const mine = latest.current;
    // Agents announce every call, so an older answer may come back last.
    const isLatest = () => isHere() && mine === latest.current;
    void Promise.all([call('agent.status'), call('agent.connections'), call('agent.reaches')])
      .then(([status, connections, reaches]) => {
        if (isLatest()) setLoaded({ lists: { status, connections, reaches }, problem: null });
      })
      .catch((error) => {
        if (isLatest()) setLoaded(({ lists }) => ({ lists, problem: errorMessage(error) }));
      });
  }, []);
  useEffect(() => {
    read();
    return onEngine('agentChanged', read);
  }, [read]);
  return [loaded, read];
}

const attempt = (work: Promise<unknown>, after: () => void) =>
  void work.then(after, (error) => toastError(t("Couldn't change the agent settings"), error));

/** The row goes away with the button that was pressed, so the keyboard moves to a neighbor first. */
function leaveRow(button: HTMLElement): void {
  const row = button.closest('[data-setting]');
  const group = row?.closest<HTMLElement>('section');
  const isRow = (one: Element | null | undefined) => (one?.matches('[data-setting]') ? one : null);
  const near = isRow(row?.nextElementSibling) ?? isRow(row?.previousElementSibling);
  const target = near?.querySelector<HTMLElement>('[data-remove]') ?? group;
  if (target === group && group) group.tabIndex = -1;
  target?.focus({ preventScroll: true });
}

export function AgentsPage() {
  const isOn = useSettings((settings) => settings.agents.enabled);
  const [{ lists, problem }, read] = useLists();
  return (
    <>
      <p>
        {t(
          'Agents such as coding assistants in your terminal can read, edit and send the requests of your workspace. They never see the secrets you saved, and you are asked before they change data.',
        )}
      </p>
      <Group>
        <FlagLine
          of="agents.enabled"
          hint={t(
            "When off, agents can't connect. Scripts they wrote stay sealed until you approve them.",
          )}
        />
        {isOn && (
          <FlagLine
            of="agents.quickActions"
            hint={t(
              "In the Send menu, and next to errors and failed tests. Their send limits cover the app's tools only.",
            )}
          />
        )}
        <KeepChats />
      </Group>
      {isOn && problem && !lists && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={read}>
              {t('Try again')}
            </Button>
          }
        >
          {t("Couldn't read the agent settings")}. {problem}
        </Banner>
      )}
      {isOn && !lists && !problem && <Skeleton />}
      {isOn && lists && (
        <>
          <Connect status={lists.status} />
          <Connections connections={lists.connections} read={read} />
          <Scripts read={read} />
          <Reaches reaches={lists.reaches} read={read} />
        </>
      )}
    </>
  );
}

function KeepChats() {
  const saved = useSettings((settings) => settings.agents.keepDays);
  const days = useTypedNumber(saved, (keepDays) =>
    changeSettings({ agents: { ...useSettings.getState().agents, keepDays } }),
  );
  return (
    <Line
      of="agents.keepDays"
      hint={t('Older conversations are deleted when the app starts. 0 keeps them forever.')}
    >
      <NumberField
        label={titleOf('agents.keepDays')}
        showLabel={false}
        max={3650}
        unit={t('days')}
        placeholder={String(saved)}
        {...days}
      />
    </Line>
  );
}

interface ListProps {
  read: () => void;
}

function Connections({ connections, read }: ListProps & { connections: AgentConnectionView[] }) {
  return (
    <Group title={t('Connected agents')}>
      {connections.length === 0 && (
        <p className={styles.note}>
          {t('None yet. The app asks you the first time an agent connects.')}
        </p>
      )}
      {connections.map((one) => (
        <Line
          key={`${one.workspace} ${one.name}`}
          title={one.name}
          hint={t('Workspace {workspace}', { workspace: one.workspaceName ?? one.workspace })}
        >
          <Select
            label={t('Access of {agent}', { agent: one.name })}
            value={one.access}
            options={[
              { value: 'read', label: t('Read only') },
              { value: 'ask', label: t('Ask before changes') },
              { value: 'edit', label: t('Edit without asking') },
            ]}
            onChange={(access) =>
              attempt(
                call('agent.setAccess', { workspace: one.workspace, name: one.name, access }),
                read,
              )
            }
          />
          <IconButton
            data-remove
            label={t('Remove {agent}', { agent: one.name })}
            tooltip={t('Remove')}
            icon={Trash2}
            onClick={({ currentTarget }) =>
              attempt(call('agent.revoke', { workspace: one.workspace, name: one.name }), () => {
                leaveRow(currentTarget);
                toast(t('Removed {agent}', { agent: one.name }), {
                  kind: 'ok',
                  description: t('It has to ask again before it can connect.'),
                });
                read();
              })
            }
          />
        </Line>
      ))}
    </Group>
  );
}

function Scripts({ read }: ListProps) {
  const scripts = useAgents((state) => state.scripts);
  return (
    <Group title={t('Scripts written by agents')}>
      {scripts.length === 0 && (
        <p className={styles.note}>
          {t('None yet. Scripts agents write are listed here for you to review.')}
        </p>
      )}
      {scripts.map((script) => (
        <Line
          key={`${script.item} ${script.hash}`}
          title={namedOr(script.name)}
          hint={script.approved ? t('Approved.') : t('Runs sealed until you approve it.')}
        >
          {script.approved ? (
            <Button
              icon={Lock}
              onClick={() =>
                attempt(call('agent.review', { hash: script.hash, approved: false }), read)
              }
            >
              {t('Seal again')}
            </Button>
          ) : (
            <Button icon={ScrollText} onClick={() => review(script)}>
              {t('Review script')}
            </Button>
          )}
        </Line>
      ))}
    </Group>
  );
}

function Reaches({ reaches, read }: ListProps & { reaches: AgentReachView[] }) {
  return (
    <Group title={t('Known addresses in this workspace')}>
      <p className={`${styles.note} ${styles.lead}`}>
        {reaches.length
          ? t('Agents may send here what you already sent. For anything new you are asked.')
          : t('None yet. Addresses you send to are listed here, with the secrets that went along.')}
      </p>
      {reaches.map((one) => (
        <Line
          key={`${one.secret} ${one.origin}`}
          title={one.origin}
          hint={one.secret ? t('Receives {secret}', { secret: one.secret }) : undefined}
          mono
        >
          <IconButton
            data-remove
            label={t('Forget {address}', { address: `${one.origin} ${one.secret}`.trim() })}
            tooltip={t('Forget')}
            icon={Trash2}
            onClick={({ currentTarget }) =>
              attempt(call('agent.removeReach', { secret: one.secret, origin: one.origin }), () => {
                leaveRow(currentTarget);
                read();
              })
            }
          />
        </Line>
      ))}
    </Group>
  );
}

/** The short name works only where the terminal finds it, so until then the full path is shown. */
function Connect({ status }: { status: AgentStatus }) {
  const info = useCommandLine((state) => state.info);
  useEffect(() => {
    if (useCommandLine.getState().info === undefined) void check();
  }, []);
  if (!status.supported) {
    return <Banner>{t('Connecting an agent is not available on Windows yet.')}</Banner>;
  }
  if (!status.program) {
    return <Banner>{t("This version doesn't come with an {cli} command to install.")}</Banner>;
  }
  const isReady = info?.state === 'ready';
  const program = isReady && info.reachable ? COMMAND : status.program;
  return (
    <Group title={t('Connect an agent')}>
      {info && !isReady && (
        <Line
          title={t('The {cli} command for your terminal')}
          hint={
            info.state === 'absent' ? t('Install it to use the short name below.') : describe(info)
          }
        >
          <CommandActions info={info} />
        </Line>
      )}
      {isReady && info.fix && <CommandFix command={info.fix} />}
      {agentCommands(program, COMMAND).map(({ agent, text, hint }) => (
        <Line key={agent} title={agent} hint={hint?.()} wide>
          <code className={`mono selectable ${styles.agentCommand}`}>{text}</code>
          <IconButton
            label={t('Copy the command for {agent}', { agent })}
            icon={Copy}
            onClick={() => void copyText(text)}
          />
        </Line>
      ))}
      <p className={styles.note}>
        {t(
          'An agent that can run commands on your computer can also use the {cli} command. These permissions cover the tools only.',
        )}
      </p>
    </Group>
  );
}
