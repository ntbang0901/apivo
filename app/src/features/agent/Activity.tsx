import { Bot, CircleStop, GitCompare, Undo2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { AgentStepView, AgentTurnView, AgentWorking } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { EmptyState } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { readAgents, useAgents, useAgentsOn } from '../parts/agentState';
import { timeOf } from '../parts/days';
import styles from './agent.module.css';

/** What a running call is doing, as a sentence about the agent. */
export function doing({ by, tool, about, waiting }: AgentWorking): string {
  const values = { agent: by, item: about || t('the workspace') };
  if (waiting) return t('{agent} is waiting for your answer', values);
  switch (tool) {
    case 'edit':
    case 'replace_text':
    case 'move':
    case 'delete':
    case 'create':
    case 'set_variables':
      return t('{agent} is editing {item}', values);
    case 'send_request':
      return t('{agent} is sending {item}', values);
    case 'run_tests':
      return t('{agent} is running {item}', values);
    default:
      return t('{agent} is reading {item}', values);
  }
}

export const stopAgents = (session?: string): void =>
  void call('agent.stop', session ? { session } : {}).catch((error) =>
    toastError(t("Couldn't stop the agent"), error),
  );

export async function undoTurn(turn: number): Promise<void> {
  try {
    const report = await call('agent.undo', { turn });
    const changes = t('Undid {count} {count:change|changes}.', { count: report.undone });
    const { needsChoice, kept, sent } = report;
    const rest = [
      needsChoice.length &&
        t('{count} {count:needs|need} your choice.', { count: needsChoice.length }),
      kept.length && t('Left as they are: {names}.', { names: kept.map(namedOr).join(', ') }),
      sent.length &&
        t("Already sent, can't be undone: {names}.", { names: sent.map(namedOr).join(', ') }),
    ].filter(Boolean);
    const isWhole = !needsChoice.length && !kept.length;
    toast(changes, {
      kind: isWhole ? 'ok' : 'warn',
      description: rest.join(' ') || undefined,
    });
  } catch (error) {
    toastError(t("Couldn't undo the turn"), error);
  }
  await readAgents();
}

function said(step: AgentStepView): string {
  const name = namedOr(step.name);
  switch (step.kind) {
    case 'edit':
      return t('Edited {name}', { name });
    case 'create':
      return t('Created {name}', { name });
    case 'delete':
      return t('Moved {name} to the trash', { name });
    case 'move':
      return t('Moved {name}', { name });
    case 'variable':
      return t('Set the variable {name}', { name });
    case 'setting':
      return t('Changed the setting {name}', { name });
    default:
      return step.method ? t('Sent {name}', { name }) : t('Ran {name}', { name });
  }
}

const HAS_DIFF = ['edit', 'create', 'delete', 'variable', 'setting'];

async function compare(turn: number, step: AgentStepView): Promise<void> {
  try {
    const { before, after } = await call('agent.change', { turn, step: step.id });
    await openDialog<void>((close) => (
      <Dialog size="lg" title={said(step)} onClose={() => close()} cancelLabel={t('Close')}>
        <div className={styles.compare}>
          <CompareView
            left={{ title: t('Before'), text: before }}
            right={{ title: t('After'), text: after }}
          />
        </div>
      </Dialog>
    ));
  } catch (error) {
    toastError(t("Couldn't show the change"), error);
  }
}

async function choose(turn: number, step: number, goBack: boolean): Promise<void> {
  try {
    await call('agent.resolve', { turn, step, goBack });
  } catch (error) {
    toastError(t("Couldn't undo the turn"), error);
  }
  await readAgents();
}

function Step({ turn, step }: { turn: number; step: AgentStepView }) {
  const opens = step.item && ['edit', 'create', 'move', 'send'].includes(step.kind);
  const sent = step.kind === 'send';
  return (
    <li className={styles.step}>
      {opens ? (
        <button type="button" className={styles.link} onClick={() => openItem(step.item)}>
          {said(step)}
        </button>
      ) : (
        <span>{said(step)}</span>
      )}
      {sent && step.url && (
        <span className={`mono ${styles.note}`}>
          {step.method} {step.url}
          {step.status !== null && ` → ${step.status}`}
        </span>
      )}
      {step.state === 'undone' && <span className={styles.what}>{t('Undone')}</span>}
      {step.state === 'kept' && <span className={styles.what}>{t('Left as it is')}</span>}
      {!step.done && <span className={styles.what}>{t('Cut short or still running')}</span>}
      {HAS_DIFF.includes(step.kind) && (
        <IconButton
          label={t('Compare before and after: {name}', { name: said(step) })}
          icon={GitCompare}
          size="sm"
          onClick={() => void compare(turn, step)}
        />
      )}
      {step.state === 'conflict' && (
        <span className={styles.choice}>
          <span>
            {step.parts.length
              ? t('You also changed {parts}.', { parts: step.parts.join(', ') })
              : t('You changed it since.')}
          </span>
          <Button size="sm" onClick={() => void choose(turn, step.id, false)}>
            {t('Keep mine')}
          </Button>
          <Button size="sm" onClick={() => void choose(turn, step.id, true)}>
            {t('Go back')}
          </Button>
        </span>
      )}
    </li>
  );
}

/** An undo is a turn of its own; `program` names the agent when it was not the user's. */
function whose({ by, program }: AgentTurnView): string {
  if (by !== 'Undo') return by;
  return program ? t('{agent} undid a turn', { agent: program }) : t('You undid a turn');
}

function Turn({ turn }: { turn: AgentTurnView }) {
  const changed = turn.steps.some((step) => step.kind !== 'send');
  const sent = turn.steps.some((step) => step.kind === 'send');
  const [isBusy, setBusy] = useState(false);
  const undo = async () => {
    setBusy(true);
    await undoTurn(turn.id);
    setBusy(false);
  };
  return (
    <section className={styles.turn} aria-label={`${whose(turn)} ${timeOf(turn.startedAt)}`}>
      <header className={styles.turnHead}>
        <Bot size={14} aria-hidden />
        <span className={styles.name}>{whose(turn)}</span>
        <time className={styles.note}>{timeOf(turn.startedAt)}</time>
        {turn.undone ? (
          <span className={styles.what}>{t('Undone')}</span>
        ) : (
          changed && (
            <Button size="sm" icon={Undo2} busy={isBusy} onClick={() => void undo()}>
              {turn.by === 'Undo' ? t('Redo') : t('Undo turn')}
            </Button>
          )
        )}
      </header>
      {turn.undone && sent && (
        <p className={styles.note}>{t("Requests already sent can't be undone.")}</p>
      )}
      <ul className={styles.steps}>
        {turn.steps.map((step) => (
          <Step key={step.id} turn={turn.id} step={step} />
        ))}
      </ul>
    </section>
  );
}

export function Activity() {
  const turns = useAgents((state) => state.turns);
  const working = useAgents((state) => state.working);
  const isOn = useAgentsOn();
  useEffect(() => void readAgents(), []);
  if (!isOn) return null;
  if (!turns.length && !working.length) {
    return (
      <EmptyState icon={Bot} title={t('No agent has changed anything here')}>
        {t('Connect an agent in Settings > Agents. What it changes and sends is listed here.')}
      </EmptyState>
    );
  }
  return (
    <div className={styles.activity}>
      {working.map((one, at) => (
        // An agent may make the same call twice at once.
        <p key={`${at} ${one.session}`} className={styles.working}>
          <span className={styles.dot} aria-hidden />
          <span>{doing(one)}</span>
          <Button size="sm" icon={CircleStop} onClick={() => stopAgents(one.session)}>
            {t('Stop')}
          </Button>
        </p>
      ))}
      {turns.map((turn) => (
        <Turn key={turn.id} turn={turn} />
      ))}
    </div>
  );
}
