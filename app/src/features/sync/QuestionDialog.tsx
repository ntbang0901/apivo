import { type KeyboardEvent, useEffect, useMemo, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { CompareView } from '@/editor/CompareView';
import type { AnswerWith } from '@/engine/api';
import { call, currentWorkspace, errorMessage } from '@/engine/client';
import { AskAi } from '@/features/parts/AskAi';
import { askConflict } from '@/features/parts/agentAsk/actions';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { confirm, isDialogOpen, openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { AnswerButtons } from './questions/AnswerButtons';
import { type Answered, type Look, QuestionBar } from './questions/QuestionBar';
import { groupsOf, QuestionList } from './questions/QuestionList';
import styles from './questions/questions.module.css';
import { ResultPane } from './questions/ResultPane';
import { SpotList } from './questions/SpotList';
import { useQuestions } from './questions/useQuestions';
import { DONE, mySide, theirSide } from './questions/words';
import { fieldName } from './words';

/** Opens the choice dialog, starting at item `item` when given. */
export async function openQuestions(item?: string): Promise<void> {
  if (isDialogOpen()) return;
  await openDialog((close) => <Questions start={item ?? null} close={close} />);
}

async function undo(id: string): Promise<boolean> {
  try {
    await call('sync.undoAnswer', { undo: id });
    return true;
  } catch (error) {
    toastError(t("Couldn't undo"), error);
    return false;
  }
}

/** A copy being merged by hand. `from` is the file version at the start, `start` the text prefilled. */
interface Merging {
  from: string;
  start: string;
  text: string;
}

function Questions({ start, close }: { start: string | null; close: () => void }) {
  const [reveal, setReveal] = useState(false);
  const [at, setAt] = useState<string | null>(null);
  const [look, setLook] = useState<Look>('spots');
  /** Per item, so moving back and forth keeps the choices made. */
  const [picked, setPicked] = useState<Record<string, string[]>>({});
  const [merging, setMerging] = useState<Merging | null>(null);
  const [answered, setAnswered] = useState<Answered | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [workspace] = useState(currentWorkspace);
  const { list, problem, reload, drop } = useQuestions(reveal);

  const groups = useMemo(() => groupsOf(list ?? []), [list]);
  const ordered = groups.flatMap(({ questions }) => questions);
  const found = ordered.findIndex(({ id, item }) => (at ? id === at : item === start));
  const index = Math.max(found, 0);
  const question = ordered[index];
  const spots = question?.spots ?? [];
  const picks = (question && picked[question.id])?.filter((key) =>
    spots.some((spot) => spot.key === key),
  );
  const canPick = spots.length > 1;
  // Once there is a list keep it until the dialog closes, so the right column does not change width midway.
  const [hasList, setHasList] = useState(false);
  if (ordered.length > 1 && !hasList) setHasList(true);
  // The list arrives later and the viewed item is the first: pin it so the next read does not jump to
  // another.
  const shown = question?.id;
  useEffect(() => {
    if (shown && !at) setAt(shown);
  }, [shown, at]);

  const open = (id: string) => {
    setAt(id);
    setMerging(null);
    setFailure(null);
  };
  const go = (by: number) => {
    const next = ordered[(index + by + ordered.length) % ordered.length];
    if (next) open(next.id);
  };
  const setPicks = (keys: string[]) => {
    if (question) setPicked({ ...picked, [question.id]: keys });
    setFailure(null);
  };
  const answer = async (take: AnswerWith, more: { other?: string[] } = {}) => {
    if (!question || busy || currentWorkspace() !== workspace) return;
    setBusy(true);
    try {
      const text = take === 'merged' && merging ? { text: merging.text, from: merging.from } : {};
      const done = await call('sync.answer', { question: question.id, take, ...more, ...text });
      const name = namedOr(question.name);
      setMerging(null);
      setFailure(null);
      const rest = ordered.filter(({ id }) => id !== question.id);
      const next = rest[Math.min(index, rest.length - 1)];
      if (!next) {
        toast(DONE[take](), {
          kind: 'ok',
          description: name,
          action: { label: t('Undo'), run: () => void undo(done.undo) },
        });
        return close();
      }
      setAnswered({ id: question.id, name, take, undo: done.undo });
      setAt(next.id);
      drop(question.id);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };
  const apply = () => {
    if (!picks?.length) return void answer('mine');
    if (picks.length === spots.length) return void answer('theirs');
    void answer('picked', { other: picks });
  };
  const undoLast = async () => {
    if (!answered || busy) return;
    setBusy(true);
    const isBack = await undo(answered.undo);
    setAnswered(null);
    if (isBack) open(answered.id);
    reload();
    setBusy(false);
  };
  // Hand merging must edit the real text, not the masked one.
  const merge = async () => {
    if (!question || busy) return;
    setBusy(true);
    try {
      const all = await call('sync.questions', { reveal: true });
      const now = all.find(({ id }) => id === question.id);
      // Another machine just answered this question.
      if (!now) return reload();
      const mixed = picks?.length
        ? await call('sync.mixed', { question: now.id, other: picks, reveal: true })
        : { text: now.current };
      setMerging({ from: now.current, start: mixed.text, text: mixed.text });
      setAt(question.id);
      setFailure(null);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };
  /** Text being merged by hand is stored nowhere yet, so discarding it has to ask. */
  const leaveMerge = async (then: () => void) => {
    if (merging && merging.text !== merging.start) {
      const agreed = await confirm({
        title: t('Discard your merge?'),
        message: t('The edits you made to the merged version will be lost.'),
        confirmLabel: t('Discard'),
        danger: true,
      });
      if (!agreed) return;
    }
    then();
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || merging || ordered.length < 2) return;
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const target = event.target as Element;
    if (target.closest('.cm-editor, input, textarea, [role="radiogroup"]')) return;
    if (event.key === 'ArrowLeft') go(-1);
    if (event.key === 'ArrowRight') go(1);
  };

  const canCopy = isItem(question?.kind as never) || question?.kind === 'environment';
  const left = useMemo(
    () => question && { title: mySide(question), text: question.current },
    [question],
  );
  const right = useMemo(
    () => question && { title: theirSide(question), text: question.other },
    [question],
  );
  return (
    <Dialog
      title={
        question
          ? t('Resolve conflict in “{name}”', { name: namedOr(question.name) })
          : t('Conflicts')
      }
      description={
        question &&
        t('Edited on two machines: {parts}. All other changes were merged automatically.', {
          parts: question.fields.map(fieldName).join(', '),
        })
      }
      size="lg"
      tall
      onClose={() => void leaveMerge(close)}
      onKeyDown={press}
      steady={merging !== null}
      waiting={!question || busy}
      extra={
        question && !merging ? (
          <>
            <AskAi
              size="md"
              tooltip={t('Ask an agent to explain the difference')}
              onAsk={() => {
                close();
                askConflict(question.id, question.name, () => void openQuestions(question.item));
              }}
            />
            <AnswerButtons
              canPick={canPick}
              canCopy={canCopy}
              busy={busy}
              onAnswer={(take) => void answer(take)}
              onApply={apply}
              onMerge={() => void merge()}
            />
          </>
        ) : question ? (
          <>
            <Button variant="primary" busy={busy} onClick={() => void answer('merged')}>
              {t('Use merged version')}
            </Button>
            <Button
              disabled={busy}
              onClick={() =>
                void leaveMerge(() => {
                  setMerging(null);
                  setFailure(null);
                  reload();
                })
              }
            >
              {t('Back to comparison')}
            </Button>
          </>
        ) : undefined
      }
    >
      <div className={styles.question}>
        {problem && (
          <Banner kind="error" actions={<Button onClick={reload}>{t('Try again')}</Button>}>
            {problem}
          </Banner>
        )}
        {failure && <Banner kind="error">{failure}</Banner>}
        {!list && !problem && <Spinner />}
        {list && !question && (
          <EmptyState title={t('No conflicts left')}>
            {t('They may have just been resolved on another machine.')}
          </EmptyState>
        )}
        {question && left && right && (
          <div className={styles.columns}>
            {hasList && !merging && (
              <QuestionList groups={groups} open={question.id} onOpen={open} />
            )}
            <div className={styles.main}>
              {!merging && (
                <QuestionBar
                  at={index + 1}
                  count={ordered.length}
                  answered={answered}
                  look={look}
                  onGo={go}
                  onUndo={() => void undoLast()}
                  onLook={setLook}
                  onOpen={
                    nodeOf(question.item)
                      ? () => {
                          openItem(question.item);
                          close();
                        }
                      : null
                  }
                />
              )}
              {merging ? (
                <div className={styles.compare}>
                  <CodeEditor
                    label={t('Merged version')}
                    language="yaml"
                    value={merging.text}
                    onChange={(text) => setMerging({ ...merging, text })}
                  />
                </div>
              ) : look === 'yaml' ? (
                <div className={styles.compare}>
                  <CompareView key={question.id} bare left={left} right={right} />
                </div>
              ) : (
                <SpotList
                  key={question.id}
                  question={question}
                  picks={picks ?? []}
                  onPick={(key, isOther) => {
                    const others = (picks ?? []).filter((one) => one !== key);
                    setPicks(isOther ? [...others, key] : others);
                  }}
                />
              )}
              {canPick && !merging && (
                <ResultPane
                  key={`${question.id} result`}
                  question={question}
                  picks={picks ?? []}
                  reveal={reveal}
                  onReset={() => setPicks([])}
                />
              )}
              {question.hidden && !merging && (
                <Checkbox
                  label={t('Show secret values too')}
                  checked={reveal}
                  onChange={setReveal}
                />
              )}
            </div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
