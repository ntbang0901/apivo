import { GitCompare } from 'lucide-react';
import { useState } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { AgentStepView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { useSlow } from '@/ui/delay';
import { openDialog } from '@/ui/dialogs';
import { Badge, MethodLabel, StatusBadge } from '@/ui/Labels';
import { toastError } from '@/ui/toast';
import { readAgents, useAgents } from '../parts/agentState';
import styles from './agent.module.css';
import { did } from './words';

interface Props {
  turn: number;
  /** Who made the turn. */
  by: string;
  step: AgentStepView;
  /** A conflict is being settled, so its buttons are about to go away. */
  onChoose: () => void;
}

const HAS_DIFF = ['edit', 'create', 'delete', 'variable', 'setting'];

async function compare(turn: number, step: AgentStepView): Promise<void> {
  try {
    const { before, after } = await call('agent.change', { turn, step: step.id });
    await openDialog<void>((close) => (
      <Dialog size="lg" title={did(step)} onClose={() => close()}>
        <div className={styles.whole}>
          <CompareView
            left={{ title: t('Before'), text: before }}
            right={{ title: t('After'), text: after }}
            layout={before && after ? 'columns' : 'lines'}
          />
        </div>
      </Dialog>
    ));
  } catch (error) {
    toastError(t("Couldn't show the change"), error);
  }
}

/** What the user changed since, so taking the agent's work back needs their word. */
function Choice({ turn, step, onChoose }: Omit<Props, 'by'>) {
  const [chosen, setChosen] = useState<'mine' | 'back' | null>(null);
  const choose = async (goBack: boolean) => {
    if (chosen) return;
    setChosen(goBack ? 'back' : 'mine');
    onChoose();
    try {
      await call('agent.resolve', { turn, step: step.id, goBack });
    } catch (error) {
      toastError(t("Couldn't undo the turn"), error);
    }
    await readAgents();
    setChosen(null);
  };
  const question = step.parts.length
    ? t('You also changed {parts}.', { parts: step.parts.join(', ') })
    : t('You changed it since.');
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset cannot be laid out in a flex row
    <span
      role="group"
      tabIndex={-1}
      aria-label={`${did(step)}. ${question}`}
      data-choice
      className={styles.choice}
    >
      <span>{question}</span>
      <Button size="sm" busy={chosen === 'mine'} onClick={() => void choose(false)}>
        {t('Keep mine')}
      </Button>
      <Button size="sm" busy={chosen === 'back'} onClick={() => void choose(true)}>
        {t('Undo anyway')}
      </Button>
    </span>
  );
}

export function Step({ turn, by, step, onChoose }: Props) {
  const isThere = useTree(({ nodes }) => step.item in nodes);
  const isRunning = useAgents(({ working }) => working.some((one) => one.by === by));
  const isOpenEnded = useSlow(!step.done);
  const words = did(step);
  return (
    <li className={styles.step}>
      {isThere ? (
        <button
          type="button"
          className={styles.link}
          title={words}
          onClick={() => openItem(step.item)}
        >
          {words}
        </button>
      ) : (
        <span className={styles.name} title={words}>
          {words}
        </span>
      )}
      {HAS_DIFF.includes(step.kind) && (
        <IconButton
          label={t('Compare before and after: {name}', { name: words })}
          tooltip={t('Compare before and after')}
          icon={GitCompare}
          size="sm"
          onClick={() => void compare(turn, step)}
        />
      )}
      {step.method && (
        <span className={styles.sent}>
          <MethodLabel method={step.method} short />
          {step.url && (
            <span className={`mono selectable ${styles.url}`} title={step.url}>
              {step.url}
            </span>
          )}
          {step.status !== null ? (
            <StatusBadge status={step.status} />
          ) : (
            step.done && <Badge tone="error">{t('No response')}</Badge>
          )}
        </span>
      )}
      {step.state === 'undone' && <span className={styles.what}>{t('Undone')}</span>}
      {step.state === 'kept' && <span className={styles.what}>{t('Left as it is')}</span>}
      {isOpenEnded && (
        <span className={styles.what}>{isRunning ? t('Running') : t('Cut short')}</span>
      )}
      {step.state === 'conflict' && <Choice turn={turn} step={step} onChoose={onChoose} />}
    </li>
  );
}
