import { ArrowLeftRight, GitCompare, RotateCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { CompareRules, CompareSide } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { equal } from '@/state/equal';
import { useMemory } from '@/state/memory';
import { sendRequest, useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner, EmptyState } from '@/ui/Notice';
import { attempt } from '../../parts/items';
import { useLoaded, useRefreshed } from '../../parts/useLoaded';
import { Waiting } from '../../parts/Waiting';
import styles from './compare.module.css';
import { Result } from './Result';
import { RulesPopover } from './RulesPopover';
import { changeRules, NO_RULES, type RulesChange, withIgnored } from './rules';
import { SidePicker } from './SidePicker';
import { ANY, suggestChoices, TYPING, useChoices, useSide } from './sides';

const MOST_SENDS = 30;

/** Compares two responses: two sends, a send and an example, or two examples. */
export function CompareTab({ tab }: { tab: TabData }) {
  const { id } = tab;
  const [choices, choose] = useChoices(id);
  const isOpen = useDocs(({ docs }) => docs[id] !== undefined);
  const report = useSends(({ reports }) => reports[id]?.id ?? '');
  const { value: sends } = useLoaded(id === ANY ? null : `${id} ${report}`, () =>
    call('history.list', { item: id, limit: MOST_SENDS }),
  );
  useEffect(() => {
    if (id !== ANY) void openDoc(id);
  }, [id]);
  useEffect(() => {
    // The user opens the pane from one side; the other is preselected as sensibly as possible.
    if (!sends || !isOpen || (choices.left && choices.right)) return;
    const next = suggestChoices(id, sends, choices);
    if (!equal(next, choices)) choose(next);
  }, [id, sends, isOpen, choices, choose]);
  const left = useSide(tab, choices.left, choices.right);
  const right = useSide(tab, choices.right, choices.left);
  const holder = left.example ?? right.example;
  const [own, setOwn] = useMemory<CompareRules>(`compare rules ${id}`, NO_RULES);
  const rules = holder?.rules ?? own;
  const isReady = left.side !== null && right.side !== null;
  const [round, setRound] = useState(0);
  const key = isReady ? JSON.stringify([left.key, right.key, rules, round]) : null;
  const isEditing = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const compare = async () => ({
    answers: await call('example.compare', {
      left: left.side as CompareSide,
      right: right.side as CompareSide,
      rules,
      texts: true,
    }),
    // The name travels with the result, because the old result still shows while comparing other sides.
    titles: [left.title, right.title] as [string, string],
  });
  const { value, problem, isSlow } = useRefreshed(key, compare, isEditing ? TYPING : 0);
  const change = (next: RulesChange, title = t('Comparison rules changed')) => {
    if (holder) void changeRules(holder, next, title);
    else setOwn(next);
  };
  const picker = { tab, choices, sends: sends ?? [] };
  return (
    <div className={styles.tab}>
      <header className={styles.head}>
        <SidePicker
          {...picker}
          label={t('Left')}
          title={left.title}
          choice={choices.left}
          onChange={(next) => choose({ ...choices, left: next })}
        />
        <IconButton
          label={t('Swap sides')}
          icon={ArrowLeftRight}
          size="sm"
          onClick={() => choose({ left: choices.right, right: choices.left })}
        />
        <SidePicker
          {...picker}
          label={t('Right')}
          title={right.title}
          choice={choices.right}
          onChange={(next) => choose({ ...choices, right: next })}
        />
        <span className={styles.gap} />
        <Resend id={id} />
        <RulesPopover
          rules={rules}
          holder={holder?.name ?? null}
          unread={value?.answers.unread ?? []}
          onChange={change}
        />
      </header>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" icon={RotateCw} onClick={() => setRound(round + 1)}>
              {t('Try again')}
            </Button>
          }
        >
          <span className="selectable">{t("Couldn't compare: {problem}", { problem })}</span>
        </Banner>
      )}
      {!isReady && (
        <NotReady
          id={id}
          hasSides={Boolean(choices.left && choices.right)}
          isGone={Boolean(left.isGone || right.isGone)}
        />
      )}
      {isReady && !value && !problem && <Waiting />}
      {isReady && value && (
        <Result
          {...value}
          isBusy={isSlow}
          onIgnore={(place) =>
            change((now) => withIgnored(now, place), t('Now ignoring {place}', { place }))
          }
        />
      )}
    </div>
  );
}

interface NotReadyProps {
  id: string;
  hasSides: boolean;
  /** The chosen example was deleted; sending the request again will not bring it back. */
  isGone: boolean;
}

function NotReady({ id, hasSides, isGone }: NotReadyProps) {
  if (isGone) {
    return (
      <EmptyState icon={GitCompare} title={t('The example being compared no longer exists')}>
        {t('It may have just been deleted. Choose another response above.')}
      </EmptyState>
    );
  }
  return (
    <EmptyState
      icon={GitCompare}
      title={hasSides ? t('One side has no response yet') : t('Choose two responses to compare')}
      actions={id === ANY ? undefined : <Resend id={id} isBig />}
    >
      {hasSides
        ? t('Send the request, or pick an earlier send in the field above.')
        : t('Each side is the response on screen, an earlier send, or an example.')}
    </EmptyState>
  );
}

/** Send right from the comparison, to fix the server while watching differences shrink. */
function Resend({ id, isBig = false }: { id: string; isBig?: boolean }) {
  const isSending = useSends(({ sending }) => id in sending);
  const canSend = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  if (!canSend) return null;
  return (
    <Button
      size={isBig ? 'md' : 'sm'}
      variant={isBig ? 'default' : 'ghost'}
      icon={RotateCw}
      busy={isSending}
      aria-label={t('Send request')}
      title={t('Send request')}
      onClick={() => void attempt(t("Couldn't send"), () => sendRequest(id))}
    >
      <span className={isBig ? undefined : styles.words}>{t('Send request')}</span>
    </Button>
  );
}

export function CompareLabel({ tab }: { tab: TabData }) {
  useDocs(({ docs }) => docs[tab.id]);
  return (
    <>
      <GitCompare size={14} aria-hidden />
      <span className={styles.label}>{compareName(tab)}</span>
    </>
  );
}

export function compareName({ id }: TabData): string {
  const open = useDocs.getState().docs[id];
  return open
    ? t('Compare: {name}', { name: namedOr(shownName(open)) })
    : t('Compare two responses');
}
