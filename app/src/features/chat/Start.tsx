import { useState } from 'react';
import { t } from '@/i18n';
import { recall, remember } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import { Agents } from './Connect';
import styles from './chat.module.css';
import { openRequest } from './choices';
import { Notice } from './Entries';
import { setDraft, start, useChat } from './store';

const TOLD = 'chat told';

/** Said once: what the app cannot see is not for it to promise. */
function Told() {
  const [isTold, setTold] = useState(() => recall<boolean>(TOLD, false, 'app'));
  if (isTold) return null;
  return (
    <div className={styles.told}>
      <p>
        {t(
          "If you set an agent up to act without asking, apivo can't see or stop what it does outside the app.",
        )}
      </p>
      <Button
        size="sm"
        onClick={() => {
          remember(TOLD, true, 'app');
          setTold(true);
        }}
      >
        {t('Got it')}
      </Button>
    </div>
  );
}

function suggestions(): string[] {
  const open = openRequest();
  if (open) {
    const { name } = open;
    return [
      t('Explain what {name} does', { name }),
      t('Write tests for {name}', { name }),
      t('Send {name} and tell me if the answer looks right', { name }),
    ];
  }
  return [
    t('What is in this workspace?'),
    t('Which requests have no tests?'),
    t('Add a request from a cURL command I paste'),
  ];
}

function fill(text: string): void {
  setDraft(text);
  requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-chat-input]')?.focus());
}

/** What a new conversation shows before anything is said. */
export function Start() {
  const agents = useChat((state) => state.agents);
  const problem = useChat((state) => state.problem);
  const chosen = useChat((state) => agents?.find((one) => one.id === state.agent));
  const failure = useChat((state) => state.failure);
  const isStarting = useChat((state) => state.isStarting);
  const isListed = useChat((state) => state.isListed);
  // Subscribed so the suggestions follow the tab being looked at.
  useTabs((state) => state.active);

  if (!agents) {
    return (
      <div className={styles.start}>
        {problem ? (
          <p className={styles.problem} role="alert">
            {problem}
          </p>
        ) : (
          <BusyLine size={12}>{t('Looking for agents…')}</BusyLine>
        )}
      </div>
    );
  }
  const failed = failure && agents.find((one) => one.id === failure.agent);
  return (
    <div className={styles.start}>
      <Told />
      {failure && failed && <Notice entry={failure} agent={failed} retry={() => void start()} />}
      {isStarting && chosen && (
        <BusyLine size={12}>{t('Starting {agent}…', { agent: chosen.name })}</BusyLine>
      )}
      {chosen && (
        <ul className={styles.suggestions} aria-label={t('Suggestions')}>
          {suggestions().map((one) => (
            <li key={one}>
              <button type="button" onClick={() => fill(one)}>
                {one}
              </button>
            </li>
          ))}
        </ul>
      )}
      {(!chosen || isListed) && (
        <>
          <h3>{chosen ? t('Agents') : t('Connect a coding agent')}</h3>
          <Agents agents={agents} />
        </>
      )}
    </div>
  );
}
