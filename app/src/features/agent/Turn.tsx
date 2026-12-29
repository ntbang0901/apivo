import { Bot, Undo2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { AgentTurnView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { toast, toastError } from '@/ui/toast';
import { readAgents } from '../parts/agentState';
import { dayAround, momentOf, timeOf } from '../parts/days';
import styles from './agent.module.css';
import { Step } from './Step';

/** A turn can hold hundreds of steps. The latest are what the user looks for. */
const LATEST = 12;

/** `false` when it failed and the reason was reported. */
export async function undoTurn(turn: number): Promise<boolean> {
  try {
    const { undone, needsChoice } = await call('agent.undo', { turn });
    // The turn itself says what is left to choose, right where the buttons are.
    if (!needsChoice.length) {
      toast(t('Undid {count} {count:change|changes}.', { count: undone }), { kind: 'ok' });
    }
    return true;
  } catch (error) {
    toastError(t("Couldn't undo the turn"), error);
    return false;
  } finally {
    await readAgents();
  }
}

/** An undo is a turn of its own; `program` names the agent when it was not the user's. */
function whose({ by, program }: AgentTurnView): string {
  if (by !== 'Undo') return by;
  return program ? t('{agent} undid a turn', { agent: program }) : t('You undid a turn');
}

const isHeld = (box: HTMLElement | null): boolean =>
  document.activeElement === document.body || Boolean(box?.contains(document.activeElement));

export function Turn({ turn, now }: { turn: AgentTurnView; now: number }) {
  const box = useRef<HTMLElement>(null);
  const hasActed = useRef(false);
  const [isBusy, setBusy] = useState(false);
  const [isWhole, setWhole] = useState(false);
  const { steps, undone } = turn;
  const isSent = steps.some((step) => step.kind === 'send');
  const isChanged = steps.some((step) => step.kind !== 'send');
  const conflicts = steps.filter((step) => step.state === 'conflict').length;
  const hidden = isWhole || conflicts ? 0 : Math.max(0, steps.length - LATEST);

  // The pressed button is gone by now, and what is left to choose may be below the fold.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when a press took effect
  useEffect(() => {
    if (!hasActed.current || !isHeld(box.current)) return;
    hasActed.current = false;
    const choice = box.current?.querySelector<HTMLElement>('[data-choice]');
    const target = choice ?? box.current;
    target?.focus({ preventScroll: true });
    if (choice) choice.scrollIntoView({ block: 'nearest' });
  }, [undone, conflicts]);

  const showAll = () => {
    flushSync(() => setWhole(true));
    // What was pressed is gone, and the first step it brought back is where reading goes on.
    const first = box.current?.querySelector<HTMLElement>('li button') ?? box.current;
    first?.focus({ preventScroll: true });
  };
  const undo = async () => {
    hasActed.current = true;
    setBusy(true);
    await undoTurn(turn.id);
    setBusy(false);
  };
  const [today] = dayAround(now);
  const when = turn.startedAt < today ? momentOf(turn.startedAt, now) : timeOf(turn.startedAt);
  return (
    <section
      ref={box}
      tabIndex={-1}
      data-turn={turn.id}
      className={styles.turn}
      aria-label={`${whose(turn)} ${when}`}
    >
      <header className={styles.turnHead}>
        <Bot size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
        <span className={styles.name} title={turn.program || undefined}>
          {whose(turn)}
        </span>
        <time className={styles.note} dateTime={new Date(turn.startedAt).toISOString()}>
          {when}
        </time>
        {undone ? (
          <span className={styles.what}>{t('Undone')}</span>
        ) : (
          isChanged && (
            <Button size="sm" icon={Undo2} busy={isBusy} onClick={() => void undo()}>
              {turn.by === 'Undo' ? t('Redo') : t('Undo turn')}
            </Button>
          )
        )}
      </header>
      {undone && (isSent || conflicts > 0) && (
        <p className={styles.note} role="status">
          {conflicts > 0 &&
            t('{count} {count:change needs|changes need} your choice.', { count: conflicts })}
          {conflicts > 0 && isSent && ' '}
          {isSent && t("Requests already sent can't be undone.")}
        </p>
      )}
      {hidden > 0 && (
        <Button variant="ghost" size="sm" className={styles.more} onClick={showAll}>
          {t('Show {count} earlier', { count: hidden })}
        </Button>
      )}
      <ul className={styles.steps}>
        {steps.slice(hidden).map((step) => (
          <Step
            key={step.id}
            turn={turn.id}
            by={turn.by}
            step={step}
            onChoose={() => {
              hasActed.current = true;
            }}
          />
        ))}
      </ul>
    </section>
  );
}
