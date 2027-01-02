import { useEffect, useRef, useState } from 'react';
import type { SpecChange, SpecComparison } from '@/engine/api';
import { whileHere } from '@/engine/client';
import { askDecision } from '@/features/parts/agentAsk/actions';
import { sentence, t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { useBusy } from '@/ui/delay';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { toast, toastError } from '@/ui/toast';
import { type Left, openCompare, openLink } from './actions';
import { apply } from './apply';
import { ChangeDetail } from './ChangeDetail';
import { ChangeList } from './ChangeList';
import {
  answerOf,
  applyLabel,
  applyRoom,
  type Choices,
  foundAgain,
  keyOf,
  NO_CHOICES,
  rowsOf,
  taking,
  toApply,
  toggled,
} from './choices';
import styles from './specification.module.css';
import { useComparison } from './useComparison';

interface Props {
  collection: string;
  source: string | undefined;
  /** What is being read, named before there is an answer. */
  from: string;
  /** Where to go on from. */
  left: Left | undefined;
  close: () => void;
}

export function CompareDialog({ collection, source, from, left, close }: Props) {
  const { comparison, problem, isWaiting, retry, allow, match } = useComparison(collection, source);
  const [choices, setChoices] = useState<Choices>(left?.choices ?? NO_CHOICES);
  const [chosen, setChosen] = useState<SpecChange | null>(left?.picked ?? null);
  const [isBusy, setBusy] = useState(false);
  const isSlow = useBusy(isWaiting);
  const isGone = useTree(({ nodes }) => !nodes[collection]);
  const [isHere] = useState(whileHere);
  useEffect(() => {
    if (!isGone) return;
    // Another workspace was opened: this one still has the collection.
    if (isHere()) toast(t('The collection was deleted.'), { kind: 'warn' });
    close();
  }, [isGone, isHere, close]);

  const ready = comparison && !comparison.consent ? comparison : null;
  const order = ready ? toApply(ready.id, ready.changes, choices) : null;
  const undecided =
    ready?.changes.filter(
      (one) => one.kind === 'match' || (one.kind === 'decision' && !answerOf(one, choices)),
    ).length ?? 0;
  const submit = async () => {
    if (!order || isWaiting) return;
    setBusy(true);
    try {
      await apply(order, undecided, () => void openCompare(collection, source));
      close();
    } catch (error) {
      toastError(t("Couldn't apply the changes"), error);
      setBusy(false);
    }
  };

  const main = problem
    ? { label: t('Try again'), run: retry }
    : comparison?.consent
      ? { label: t('Download'), run: allow }
      : { label: order ? applyLabel(order) : t('Done'), run: () => void submit() };
  const isStuck = problem !== null || Boolean(comparison?.consent);

  return (
    <Dialog
      title={t('Differences with the specification')}
      description={ready?.source || from || undefined}
      size="full"
      tall
      flush
      steady
      onClose={close}
      onSubmit={main.run}
      submitLabel={main.label}
      submitRoom={ready?.changes.length ? applyRoom(ready.changes) : undefined}
      submitDisabled={!isStuck && !ready}
      busy={isBusy || (isWaiting && (isStuck || ready !== null))}
      extra={
        undecided > 0 && (
          <span className={styles.open}>
            {t('{count} {count:decision is|decisions are} still open.', { count: undecided })}
          </span>
        )
      }
    >
      {problem ? (
        <EmptyState
          title={t("Couldn't compare with the specification")}
          actions={
            <Button
              onClick={() => {
                close();
                void openLink(collection, source);
              }}
            >
              {t('Choose a specification…')}
            </Button>
          }
        >
          {sentence(problem)}
        </EmptyState>
      ) : comparison?.consent ? (
        <EmptyState
          title={t('Download the specification from {host}?', { host: comparison.consent })}
        >
          {t('This address was set by someone else. Nothing is sent until you agree.')}
        </EmptyState>
      ) : ready ? (
        <Found
          comparison={ready}
          choices={choices}
          setChoices={setChoices}
          chosen={chosen}
          setChosen={setChosen}
          onMatch={match}
          onClose={close}
          onAsk={(change) => {
            close();
            const name = useTree.getState().nodes[collection]?.name ?? '';
            askDecision(
              {
                collection: { kind: 'collection', id: collection, name },
                comparison: ready.id,
                change: change.n,
                name: change.name,
              },
              () => void openCompare(collection, source, { picked: change, choices }),
            );
          }}
        />
      ) : (
        isSlow && (
          <div className={styles.waiting} role="status">
            <Spinner />
            {t('Comparing with the specification…')}
          </div>
        )
      )}
    </Dialog>
  );
}

interface FoundProps {
  comparison: SpecComparison;
  choices: Choices;
  setChoices: (change: (now: Choices) => Choices) => void;
  chosen: SpecChange | null;
  setChosen: (change: SpecChange) => void;
  onMatch: (at: string, request: string) => void;
  onClose: () => void;
  onAsk: (change: SpecChange) => void;
}

function Found(props: FoundProps) {
  const { comparison, choices, setChoices, chosen, setChosen } = props;
  const { changes, unchanged } = comparison;
  const first = rowsOf(changes, new Set(['sample'])).find((row) => 'change' in row);
  const shown = foundAgain(changes, chosen) ?? (first && 'change' in first ? first.change : null);
  const take = (taken: SpecChange[], isTaken: boolean) =>
    setChoices((now) => taking(now, taken, isTaken));
  // The button that matched a request goes away with the question, and the keyboard with it.
  const box = useRef<HTMLDivElement>(null);
  const last = useRef(comparison.id);
  useEffect(() => {
    if (last.current === comparison.id) return;
    last.current = comparison.id;
    box.current?.querySelector<HTMLElement>('[data-change][tabindex="0"]')?.focus();
  }, [comparison.id]);
  const leaveOut = (change: SpecChange, isLeftOut: boolean) =>
    setChoices((now) => ({ ...now, leftOut: toggled(now.leftOut, keyOf(change), isLeftOut) }));
  return (
    <div ref={box} className={styles.found}>
      {comparison.serversChanged && (
        <Banner kind="warn">
          {t('The server addresses changed. Nothing in the collection is rewritten for this.')}
        </Banner>
      )}
      {comparison.stripped && (
        <Banner>{t('The account or token in the address is not saved.')}</Banner>
      )}
      {changes.length ? (
        <div className={styles.panes}>
          <ChangeList
            changes={changes}
            choices={choices}
            selected={shown}
            onSelect={setChosen}
            onTake={take}
          />
          {shown ? (
            <ChangeDetail
              comparison={comparison.id}
              change={shown}
              choices={choices}
              onTake={(change, isTaken) => take([change], isTaken)}
              onLeaveOut={leaveOut}
              onMatch={props.onMatch}
              onClose={props.onClose}
              onAsk={props.onAsk}
            />
          ) : (
            <p className={styles.detail}>{t('Select a change to see it.')}</p>
          )}
        </div>
      ) : (
        <EmptyState title={t('The collection matches the specification.')}>
          {t('{count} {count:request matches|requests match} already', { count: unchanged })}
        </EmptyState>
      )}
    </div>
  );
}
