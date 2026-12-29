import { Copy, Lock, ScrollText, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { COMMAND } from '@/brand/name';
import type { AgentConnectionView, AgentReachView, AgentStatus } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { toastError } from '@/ui/toast';
import { review } from '../../parts/AgentReview';
import { useAgents } from '../../parts/agentState';
import { agentCommands } from '../agentCommands';
import { check, useCommandLine } from '../commandLine';
import { FlagLine, Group, Line } from '../Line';
import { CommandActions, CommandFix, describe } from './commandLineParts';
import styles from './pages.module.css';

interface Lists {
  status: AgentStatus | null;
  connections: AgentConnectionView[];
  reaches: AgentReachView[];
}

function useLists(): [Lists, () => void] {
  const [lists, setLists] = useState<Lists>({ status: null, connections: [], reaches: [] });
  const read = useCallback(() => {
    const isHere = whileHere();
    void Promise.all([call('agent.status'), call('agent.connections'), call('agent.reaches')])
      .then(([status, connections, reaches]) => {
        if (isHere()) setLists({ status, connections, reaches });
      })
      .catch((error) => toastError(t("Couldn't read the agent settings"), error));
  }, []);
  useEffect(() => {
    read();
    return onEngine('agentChanged', read);
  }, [read]);
  return [lists, read];
}

const attempt = (work: Promise<unknown>, after: () => void) =>
  void work.then(after, (error) => toastError(t("Couldn't change the agent settings"), error));

export function AgentsPage() {
  const isOn = useSettings((settings) => settings.agents.enabled);
  const scripts = useAgents((state) => state.scripts);
  const [{ status, connections, reaches }, read] = useLists();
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
          hint={t('Off closes the door agents connect through and hides everything about them.')}
        />
      </Group>
      {isOn && (
        <>
          <Connect status={status} />
          <Group title={t('Connected agents')}>
            {connections.length === 0 && <p className={styles.note}>{t('No agent yet.')}</p>}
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
                    { value: 'edit', label: t('Apply edits') },
                  ]}
                  onChange={(access) =>
                    attempt(
                      call('agent.setAccess', {
                        workspace: one.workspace,
                        name: one.name,
                        access,
                      }),
                      read,
                    )
                  }
                />
                <IconButton
                  label={t('Remove {agent}', { agent: one.name })}
                  icon={Trash2}
                  onClick={() =>
                    attempt(
                      call('agent.revoke', { workspace: one.workspace, name: one.name }),
                      read,
                    )
                  }
                />
              </Line>
            ))}
          </Group>
          <Group title={t('Scripts written by agents')}>
            {scripts.length === 0 && (
              <p className={styles.note}>{t('No agent has written a script.')}</p>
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
          <Group title={t('Approved addresses in this workspace')}>
            {reaches.length === 0 && (
              <p className={styles.note}>
                {t('Addresses you send to are listed here, with the secrets that went along.')}
              </p>
            )}
            {reaches.map((one) => (
              <Line
                key={`${one.secret} ${one.origin}`}
                title={one.origin}
                hint={one.secret ? t('Receives {secret}', { secret: one.secret }) : undefined}
                mono
              >
                <IconButton
                  label={t('Forget {address}', { address: `${one.origin} ${one.secret}`.trim() })}
                  icon={Trash2}
                  onClick={() =>
                    attempt(
                      call('agent.removeReach', { secret: one.secret, origin: one.origin }),
                      read,
                    )
                  }
                />
              </Line>
            ))}
          </Group>
        </>
      )}
    </>
  );
}

/** The short name works only where the terminal finds it, so until then the full path is shown. */
function Connect({ status }: { status: AgentStatus | null }) {
  const info = useCommandLine((state) => state.info);
  useEffect(() => {
    if (useCommandLine.getState().info === undefined) void check();
  }, []);
  if (!status) return null;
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
        <Line key={agent} title={agent} hint={hint?.()}>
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
