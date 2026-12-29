import { Bot, PlugZap, RotateCw } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef } from 'react';
import { flushSync } from 'react-dom';
import { t } from '@/i18n';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { readAgents, useAgents, useAgentsOn } from '../parts/agentState';
import { useToday } from '../parts/days';
import { ShowMore, useFirst } from '../parts/ShowMore';
import styles from './agent.module.css';
import { Now } from './Now';
import { Turn } from './Turn';

const PAGE = 20;

/** Keeps what the user is reading in place while newer turns arrive above it. */
function useSteady(content: unknown) {
  const box = useRef<HTMLDivElement>(null);
  const held = useRef<{ turn: string; top: number } | null>(null);
  const note = () => {
    const list = box.current;
    if (!list) return;
    const turns = [...list.querySelectorAll<HTMLElement>('[data-turn]')];
    const first = turns.find((one) => one.offsetTop + one.offsetHeight > list.scrollTop);
    held.current =
      first && list.scrollTop > 0 ? { turn: first.dataset.turn ?? '', top: first.offsetTop } : null;
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the list was redrawn
  useLayoutEffect(() => {
    const list = box.current;
    const { turn, top } = held.current ?? {};
    const same = turn && list?.querySelector<HTMLElement>(`[data-turn="${turn}"]`);
    if (list && same) list.scrollTop += same.offsetTop - (top ?? 0);
    note();
  }, [content]);
  return { box, note };
}

export function Activity() {
  const isOn = useAgentsOn();
  useEffect(() => void readAgents(), []);
  if (!isOn) return null;
  return (
    <div className={styles.activity}>
      <Now />
      <div className={styles.turns}>
        <Turns />
      </div>
    </div>
  );
}

function Turns() {
  const { turns, isRead, problem } = useAgents();
  const now = useToday();
  const { box, note } = useSteady(turns);
  const { first, left, showMore } = useFirst(turns, PAGE);
  const more = () => {
    flushSync(showMore);
    // The button may be gone now, and what it brought is where reading goes on.
    const all = box.current?.querySelectorAll<HTMLElement>('[data-turn]');
    all?.[first.length]?.focus({ preventScroll: true });
  };
  if (!isRead && problem) {
    return (
      <EmptyState
        icon={Bot}
        title={t("Couldn't read what agents did")}
        actions={
          <Button icon={RotateCw} onClick={() => void readAgents()}>
            {t('Try again')}
          </Button>
        }
      >
        <span className="selectable">{problem}</span>
      </EmptyState>
    );
  }
  if (!isRead) return <Skeleton />;
  if (!turns.length) {
    return (
      <EmptyState
        icon={Bot}
        title={t('No agent has changed anything here')}
        actions={
          <Button icon={PlugZap} onClick={() => openSettings('agents')}>
            {t('Connect an agent…')}
          </Button>
        }
      >
        {t('What agents change and send in this workspace is listed here.')}
      </EmptyState>
    );
  }
  return (
    <div ref={box} className={styles.list} onScroll={note}>
      {first.map((turn) => (
        <Turn key={turn.id} turn={turn} now={now} />
      ))}
      <ShowMore left={left} onClick={more} />
    </div>
  );
}
