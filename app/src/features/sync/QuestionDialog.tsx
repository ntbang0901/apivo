import { ChevronLeft, ChevronRight } from 'lucide-react';
import { type KeyboardEvent, useCallback, useEffect, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { CompareView } from '@/editor/CompareView';
import type { AnswerWith, QuestionView } from '@/engine/api';
import { call, currentWorkspace, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { openItem } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { isDialogOpen, openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { useSync } from './state';
import styles from './sync.module.css';
import { fieldName } from './words';

/** Mở hộp chọn, bắt đầu từ mục `item` khi có. */
export async function openQuestions(item?: string): Promise<void> {
  if (isDialogOpen()) return;
  await openDialog((close) => <Questions start={item ?? null} close={close} />);
}

const DONE: Record<AnswerWith, () => string> = {
  mine: () => t('Đã giữ bản đang dùng'),
  theirs: () => t('Đã lấy bản kia'),
  merged: () => t('Đã ghép theo bản bạn sửa'),
  both: () => t('Đã giữ cả hai bản'),
};

function ownerOf(who: QuestionView['currentBy']): string | null {
  if (who.who === 'you') return t('của bạn');
  return who.who === 'person' ? t('của {name}', { name: who.name }) : null;
}

const mySide = ({ currentBy, currentAt }: QuestionView) =>
  [t('Bản đang dùng'), ownerOf(currentBy), currentAt === null ? null : formatAgo(currentAt)]
    .filter(Boolean)
    .join(' · ');

function otherName(who: QuestionView['otherBy']): string {
  if (who.who === 'you') return t('Bản của bạn');
  if (who.who === 'person') return t('Bản của {name}', { name: who.name });
  return who.who === 'had' ? t('Bản máy này từng có') : t('Bản kia');
}

const theirSide = ({ otherBy, at }: QuestionView) => `${otherName(otherBy)} · ${formatAgo(at)}`;

/** Đọc lại mỗi khi số chỗ cần chọn đổi, ví dụ máy khác vừa chọn xong. */
function useQuestions(reveal: boolean) {
  const count = useSync(({ state }) => state?.questions ?? 0);
  const [found, setFound] = useState<QuestionView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `count` và `round` chỉ để đọc lại
  useEffect(() => {
    let stale = false;
    call('sync.questions', { reveal })
      .then((list) => {
        if (stale) return;
        setFound(list);
        setProblem(null);
      })
      .catch((error) => !stale && setProblem(errorMessage(error)));
    return () => {
      stale = true;
    };
  }, [reveal, count, round]);
  return { list: found, problem, reload: useCallback(() => setRound((now) => now + 1), []) };
}

async function undo(id: string): Promise<void> {
  try {
    await call('sync.undoAnswer', { undo: id });
  } catch (error) {
    toastError(t('Chưa hoàn tác được'), error);
  }
}

function Questions({ start, close }: { start: string | null; close: () => void }) {
  const [reveal, setReveal] = useState(false);
  const [at, setAt] = useState<string | null>(null);
  /** Bản đang ghép tay, và chữ mà nó bắt đầu từ đó. */
  const [merging, setMerging] = useState<{ from: string; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [workspace] = useState(currentWorkspace);
  const { list, problem, reload } = useQuestions(reveal);
  const found = list?.findIndex(({ id, item }) => (at ? id === at : item === start)) ?? -1;
  const index = Math.max(found, 0);
  const question = list?.[index];

  const go = (by: number) => {
    const next = list?.[(index + by + list.length) % list.length];
    if (!next) return;
    setAt(next.id);
    setMerging(null);
    setFailure(null);
  };
  const answer = async (take: AnswerWith) => {
    if (!question || busy || currentWorkspace() !== workspace) return;
    setBusy(true);
    try {
      const text = take === 'merged' && merging ? merging : {};
      const done = await call('sync.answer', { question: question.id, take, ...text });
      toast(DONE[take](), {
        kind: 'ok',
        description: namedOr(question.name),
        action: { label: t('Hoàn tác'), run: () => void undo(done.undo) },
      });
      setMerging(null);
      setFailure(null);
      const rest = list?.filter(({ id }) => id !== question.id) ?? [];
      const next = rest[Math.min(index, rest.length - 1)];
      if (!next) return close();
      setAt(next.id);
      reload();
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };
  // Ghép tay phải sửa trên chữ thật, không phải trên chữ đã che.
  const merge = async () => {
    if (!question) return;
    try {
      const open = await call('sync.questions', { reveal: true });
      const now = open.find(({ id }) => id === question.id);
      // Máy khác vừa chọn xong câu này.
      if (!now) return reload();
      setMerging({ from: now.current, text: now.current });
      setAt(question.id);
      setFailure(null);
    } catch (error) {
      setFailure(errorMessage(error));
    }
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || merging || !list || list.length < 2) return;
    const inText = (event.target as Element).closest('.cm-editor, input, textarea');
    if (inText) return;
    if (event.key === 'ArrowLeft') go(-1);
    if (event.key === 'ArrowRight') go(1);
  };

  const copyable = question && (isItem(question.kind as never) || question.kind === 'environment');
  return (
    <Dialog
      title={
        question ? t('Chọn bản cho “{name}”', { name: namedOr(question.name) }) : t('Chỗ cần chọn')
      }
      description={
        question &&
        t('Hai máy cùng sửa: {parts}. Những chỗ khác đã được ghép sẵn.', {
          parts: question.fields.map(fieldName).join(', '),
        })
      }
      size="full"
      onClose={close}
      onKeyDown={press}
      steady={merging !== null}
      waiting={!question || busy}
      extra={
        question && !merging ? (
          <>
            <Button
              variant="primary"
              busy={busy}
              data-first-focus
              onClick={() => void answer('mine')}
            >
              {t('Giữ bản đang dùng')}
            </Button>
            <Button disabled={busy} onClick={() => void answer('theirs')}>
              {t('Lấy bản kia')}
            </Button>
            <Button disabled={busy} onClick={() => void merge()}>
              {t('Ghép tay')}
            </Button>
            {copyable && (
              <Button disabled={busy} onClick={() => void answer('both')}>
                {t('Giữ cả hai')}
              </Button>
            )}
          </>
        ) : question ? (
          <>
            <Button variant="primary" busy={busy} onClick={() => void answer('merged')}>
              {t('Dùng bản vừa ghép')}
            </Button>
            <Button
              disabled={busy}
              onClick={() => {
                setMerging(null);
                setFailure(null);
                reload();
              }}
            >
              {t('Quay lại so hai bản')}
            </Button>
          </>
        ) : undefined
      }
    >
      <div className={styles.question}>
        {problem && (
          <Banner kind="error" actions={<Button onClick={reload}>{t('Thử lại')}</Button>}>
            {problem}
          </Banner>
        )}
        {failure && <Banner kind="error">{failure}</Banner>}
        {!list && !problem && <Spinner />}
        {list && !question && (
          <EmptyState title={t('Không còn chỗ nào cần chọn')}>
            {t('Có thể một máy khác vừa chọn xong.')}
          </EmptyState>
        )}
        {question && (
          <>
            <div className={styles.questionBar}>
              {list && list.length > 1 && (
                <>
                  <IconButton
                    label={t('Câu trước')}
                    icon={ChevronLeft}
                    size="sm"
                    onClick={() => go(-1)}
                  />
                  <span role="status">
                    {t('{at} trên {count}', { at: index + 1, count: list.length })}
                  </span>
                  <IconButton
                    label={t('Câu sau')}
                    icon={ChevronRight}
                    size="sm"
                    onClick={() => go(1)}
                  />
                </>
              )}
              <span className={styles.spacer} />
              {nodeOf(question.item) && (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    openItem(question.item);
                    close();
                  }}
                >
                  {t('Mở mục này')}
                </Button>
              )}
            </div>
            <div className={styles.compare}>
              {!merging ? (
                <CompareView
                  left={{ title: mySide(question), text: question.current }}
                  right={{ title: theirSide(question), text: question.other }}
                />
              ) : (
                <CodeEditor
                  label={t('Bản đang ghép')}
                  language="yaml"
                  value={merging.text}
                  onChange={(text) => setMerging({ ...merging, text })}
                />
              )}
            </div>
            {question.hidden && !merging && (
              <Checkbox label={t('Hiện cả giá trị bí mật')} checked={reveal} onChange={setReveal} />
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}
