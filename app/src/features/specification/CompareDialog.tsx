import { useEffect, useState } from 'react';
import type { SpecChange, SpecComparison } from '@/engine/api';
import { askDecision } from '@/features/parts/agentAsk/actions';
import { sentence, t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { useBusy } from '@/ui/delay';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { toast, toastError } from '@/ui/toast';
import { openCompare, openLink } from './actions';
import { apply } from './apply';
import { ChangeDetail } from './ChangeDetail';
import { ChangeList } from './ChangeList';
import {
  answerOf,
  applyLabel,
  type Choices,
  keyOf,
  NO_CHOICES,
  rowsOf,
  toApply,
  toggled,
} from './choices';
import styles from './specification.module.css';
import { useComparison } from './useComparison';

interface Props {
  collection: string;
  source: string | undefined;
  at: number | undefined;
  close: () => void;
}

export function CompareDialog({ collection, source, at, close }: Props) {
  const { comparison, problem, isWaiting, retry, allow, match } = useComparison(collection, source);
  const [choices, setChoices] = useState<Choices>(NO_CHOICES);
  const [chosen, setChosen] = useState<number | null>(at ?? null);
  const [isBusy, setBusy] = useState(false);
  const isSlow = useBusy(isWaiting);
  const isGone = useTree(({ nodes }) => !nodes[collection]);
  useEffect(() => {
    if (!isGone) return;
    toast(t('The collection was deleted.'), { kind: 'warn' });
    close();
  }, [isGone, close]);

  const ready = comparison && !comparison.consent ? comparison : null;
  const order = ready ? toApply(ready.id, ready.changes, choices) : null;
  const undecided = ready?.changes.filter(
    (one) => one.kind === 'decision' && !answerOf(one, choices),
  );
  const submit = async () => {
    if (!order || isWaiting) return;
    setBusy(true);
    try {
      await apply(order, undecided?.length ?? 0, () => void openCompare(collection, source));
      close();
    } catch (error) {
      toastError(t("Couldn't apply the changes"), error);
      setBusy(false);
    }
  };

  return (
    <Dialog
      title={t('Differences with the specification')}
      description={ready?.source}
      size="full"
      tall
      flush
      steady
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={order ? applyLabel(order) : t('Done')}
      submitDisabled={!order || isWaiting}
      busy={isBusy}
    >
      {problem ? (
        <EmptyState
          title={t("Couldn't compare with the specification")}
          actions={
            <>
              <Button onClick={retry}>{t('Try again')}</Button>
              <Button
                onClick={() => {
                  close();
                  void openLink(collection, source);
                }}
              >
                {t('Choose a specification…')}
              </Button>
            </>
          }
        >
          {sentence(problem)}
        </EmptyState>
      ) : comparison?.consent ? (
        <EmptyState
          title={t('Download the specification from {host}?', { host: comparison.consent })}
          actions={
            <Button variant="primary" data-first-focus busy={isWaiting} onClick={allow}>
              {t('Download')}
            </Button>
          }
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
              () => void openCompare(collection, source, change.n),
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
  chosen: number | null;
  setChosen: (n: number) => void;
  onMatch: (at: string, request: string) => void;
  onClose: () => void;
  onAsk: (change: SpecChange) => void;
}

function Found(props: FoundProps) {
  const { comparison, choices, setChoices, chosen, setChosen } = props;
  const { changes, unchanged } = comparison;
  const first = rowsOf(changes, new Set(['sample'])).find((row) => 'change' in row);
  const shown =
    changes.find((one) => one.n === chosen) ?? (first && 'change' in first ? first.change : null);
  const take = (change: SpecChange, isTaken: boolean) =>
    setChoices((now) =>
      change.kind === 'decision'
        ? {
            ...now,
            theirs: toggled(now.theirs, keyOf(change), isTaken),
            mine: toggled(now.mine, keyOf(change), !isTaken),
          }
        : {
            ...now,
            off: toggled(now.off, keyOf(change), !isTaken),
            leftOut: isTaken ? toggled(now.leftOut, keyOf(change), false) : now.leftOut,
          },
    );
  const leaveOut = (change: SpecChange, isLeftOut: boolean) =>
    setChoices((now) => ({ ...now, leftOut: toggled(now.leftOut, keyOf(change), isLeftOut) }));
  return (
    <div className={styles.found}>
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
            selected={shown?.n ?? null}
            onSelect={setChosen}
            onTake={take}
          />
          {shown ? (
            <ChangeDetail
              comparison={comparison.id}
              change={shown}
              choices={choices}
              onTake={take}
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
