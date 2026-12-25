import { create } from 'zustand';
import type { Doc, ReplacePlan, ReplaceProblem, ReplaceUndo } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { useSession } from '@/state/session';
import { confirm } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import styles from './replace.module.css';
import { skippedPlaces } from './rows';
import { scopeOf, searchNow, useSearch } from './state';

interface Done {
  workspace: string | undefined;
  /** Nội dung cũ của những phần tử đã ghi vào file. */
  files: ReplaceUndo[];
  /** Những bản đang sửa đã đổi. */
  drafts: { id: string; before: Doc; after: Doc }[];
}

const useLast = create<{ done: Done | null }>(() => ({ done: null }));
const workspaceNow = () => useSession.getState().workspace?.id;

export const canUndo = (): boolean => {
  const { done } = useLast.getState();
  return done !== null && done.workspace === workspaceNow();
};

const PROBLEMS: Record<ReplaceProblem, () => string> = {
  brokenJson: () => t('JSON trong body sẽ sai cú pháp'),
  emptyName: () => t('tên sẽ trống'),
  emptyAddress: () => t('địa chỉ sẽ trống'),
  emptyVariable: () => t('có biến sẽ trống tên'),
  sameVariable: () => t('có hai biến sẽ trùng tên'),
};

const MOST_LISTED = 8;

/** Hỏi lại khi việc thay làm hỏng thứ gì đó, hoặc đụng tới chỗ người dùng chưa nhìn thấy. */
async function agreed({ hits, warnings, renamed }: ReplacePlan, unseen: number): Promise<boolean> {
  if (!warnings.length && !renamed && !unseen) return true;
  const more = warnings.length - MOST_LISTED;
  return confirm({
    title: t('Thay {hits} chỗ?', { hits: formatNumber(hits) }),
    confirmLabel: t('Vẫn thay'),
    danger: warnings.length > 0,
    message: (
      <div className={styles.warnings}>
        {warnings.length > 0 && (
          <ul>
            {warnings.slice(0, MOST_LISTED).map(({ id, name, problem }) => (
              <li key={`${id} ${problem}`}>
                <strong>{name}</strong>: {PROBLEMS[problem]()}
              </li>
            ))}
            {more > 0 && <li>{t('và {count} cảnh báo khác', { count: formatNumber(more) })}</li>}
          </ul>
        )}
        {renamed > 0 && (
          <p>
            {t(
              'Có {count} biến đổi tên. Những nơi đang dùng tên cũ trong cặp ngoặc nhọn không đổi theo, trừ khi chúng cũng nằm trong kết quả này.',
              { count: renamed },
            )}
          </p>
        )}
        {unseen > 0 && (
          <p>
            {t('Trong đó có {count} chỗ chưa hiện trong danh sách.', {
              count: formatNumber(unseen),
            })}
          </p>
        )}
      </div>
    ),
  });
}

export async function replaceAll(): Promise<void> {
  const { wanted, next, result, skipped } = useSearch.getState();
  if (!result || next === null) return;
  const { stamp, total, items } = result;
  const params = {
    scope: scopeOf(wanted),
    with: next,
    stamp,
    skip: skippedPlaces(result, skipped),
  };
  const shown = items.reduce((sum, { hits }) => sum + hits.length, 0);
  try {
    const plan = await call('search.plan', params);
    if (!plan.hits || !(await agreed(plan, total - shown))) return;
    const { hits, drafts, undo } = await call('search.replace', params);
    const edited = drafts.flatMap(({ id, doc: after }) => {
      const before = docOf(id)?.doc;
      return before ? [{ id, before, after }] : [];
    });
    for (const { id, after } of edited) editDoc(id, after);
    useLast.setState({ done: { workspace: workspaceNow(), files: undo, drafts: edited } });
    useSearch.setState({ skipped: {} });
    toast(t('Đã thay {hits} chỗ', { hits: formatNumber(hits) }), {
      kind: 'ok',
      description: outcome(undo.length, edited.length),
      action: { label: t('Hoàn tác'), run: () => void undoReplace() },
    });
  } catch (error) {
    toastError(t('Chưa thay gì'), error);
  }
  void searchNow();
}

function outcome(files: number, drafts: number): string {
  const saved = t('{count} phần tử đã ghi vào file.', { count: formatNumber(files) });
  const open = t('{count} phần tử đang có thay đổi chưa lưu, hãy tự lưu khi xong.', {
    count: formatNumber(drafts),
  });
  return [files > 0 && saved, drafts > 0 && open].filter(Boolean).join(' ');
}

/** Đưa mọi thứ về trước lần thay gần nhất. */
export async function undoReplace(): Promise<void> {
  const { done } = useLast.getState();
  if (!done || !canUndo()) return;
  const isSame = ({ id, after }: Done['drafts'][number]) => equal(docOf(id)?.doc, after);
  const drafts = done.drafts.filter(isSame);
  let changed = done.drafts.filter((one) => !isSame(one)).map(({ after }) => after.name);
  const restore = (skipChanged: boolean) =>
    call('search.restore', { items: done.files, skipChanged });
  try {
    let result = changed.length ? null : await restore(false);
    changed = [...changed, ...(result?.changed ?? [])];
    if (changed.length) {
      const ok = await confirm({
        title: t('Có phần tử đã được sửa tiếp sau khi thay'),
        message: t('{names} sẽ giữ nguyên như bây giờ. Phần còn lại trở về trước khi thay.', {
          names: listed(changed),
        }),
        confirmLabel: t('Hoàn tác phần còn lại'),
      });
      if (!ok) return;
      result = await restore(true);
    }
    for (const { id, before } of drafts) editDoc(id, before);
    useLast.setState({ done: null });
    toast(t('Đã hoàn tác lần thay'), {
      kind: 'ok',
      description: t('{count} phần tử trở về như cũ.', {
        count: formatNumber((result?.restored ?? 0) + drafts.length),
      }),
    });
  } catch (error) {
    toastError(t('Chưa hoàn tác được'), error);
  }
}

function listed(names: string[]): string {
  const some = names.slice(0, MOST_LISTED).join(', ');
  const more = names.length - MOST_LISTED;
  return more > 0 ? t('{names} và {count} phần tử khác', { names: some, count: more }) : some;
}
