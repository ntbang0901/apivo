import { create } from 'zustand';
import { variableTools } from '@/editor/tools';
import type { Doc, ReplacePlan, ReplaceProblem, ReplaceUndo } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { confirm, openDialog } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { listed, titleOf } from '../parts/titles';
import styles from './replace.module.css';
import { countChosen, skippedPlaces } from './rows';
import { scopeOf, searchNow, useSearch } from './state';

interface Done {
  workspace: string | undefined;
  /** Nội dung cũ của những phần tử đã ghi vào file. */
  files: ReplaceUndo[];
  /** Những bản đang sửa đã đổi. */
  drafts: { id: string; before: Doc; after: Doc }[];
}

const useReplace = create<{ done: Done | null; working: boolean }>(() => ({
  done: null,
  working: false,
}));
const workspaceNow = () => useSession.getState().workspace?.id;

export const useIsReplacing = (): boolean => useReplace(({ working }) => working);

/** Bấm liên tiếp cũng chỉ làm một lần. */
async function once(work: () => Promise<void>): Promise<void> {
  if (useReplace.getState().working) return;
  useReplace.setState({ working: true });
  try {
    await work();
  } finally {
    useReplace.setState({ working: false });
  }
}

export const canReplace = (): boolean => {
  const { result, next, skipped } = useSearch.getState();
  return next !== null && countChosen(result, skipped) > 0 && !useReplace.getState().working;
};

export const canUndo = (): boolean => {
  const { done, working } = useReplace.getState();
  return !working && done !== null && done.workspace === workspaceNow();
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
  if (!warnings.length && !renamed.length && !unseen) return true;
  const more = warnings.length - MOST_LISTED;
  const answer = await openDialog<boolean>((close) => (
    <Dialog
      title={t('Thay {hits} chỗ?', { hits: formatNumber(hits) })}
      submitLabel={t('Vẫn thay')}
      danger={warnings.length > 0}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      <div className={styles.warnings}>
        {warnings.length > 0 && (
          <ul>
            {warnings.slice(0, MOST_LISTED).map(({ id, name, problem }) => (
              <li key={`${id} ${problem}`}>
                <strong>{titleOf({ id, name })}</strong>: {PROBLEMS[problem]()}
              </li>
            ))}
            {more > 0 && <li>{t('và {count} cảnh báo khác', { count: formatNumber(more) })}</li>}
          </ul>
        )}
        {renamed.length > 0 && <Renamed list={renamed} onLeave={() => close(false)} />}
        {unseen > 0 && (
          <p>
            {t('Trong đó có {count} chỗ chưa hiện trong danh sách.', {
              count: formatNumber(unseen),
            })}
          </p>
        )}
      </div>
    </Dialog>
  ));
  return answer ?? false;
}

interface RenamedProps {
  list: ReplacePlan['renamed'];
  onLeave: () => void;
}

/** Thay chữ chỉ đổi tên ở nơi khai báo; muốn đổi cả nơi dùng thì có việc riêng cho nó. */
function Renamed({ list, onLeave }: RenamedProps) {
  const { rename } = variableTools();
  return (
    <>
      <p>
        {t(
          'Có {count} biến đổi tên. Những nơi đang dùng tên cũ trong cặp ngoặc nhọn không đổi theo, trừ khi chúng cũng nằm trong kết quả này.',
          { count: list.length },
        )}
      </p>
      {rename && (
        <ul>
          {list.slice(0, MOST_LISTED).map(({ scope, from, to }) => (
            <li key={`${scope} ${from}`}>
              <strong>{from}</strong> → <strong>{to}</strong>{' '}
              <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                  onLeave();
                  void rename(scope, from, to);
                }}
              >
                {t('Đổi tên ở mọi nơi dùng…')}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** Thay xong trước cú bấm thứ hai của một lần bấm đúp thì cú đó không phải là muốn thay nữa. */
const DOUBLE_CLICK = 500;
let finished = Number.NEGATIVE_INFINITY;

export async function replaceAll(): Promise<void> {
  if (performance.now() - finished > DOUBLE_CLICK) await once(replace);
}

async function replace(): Promise<void> {
  const { wanted, next, result, skipped } = useSearch.getState();
  if (!result || next === null) return;
  const workspace = workspaceNow();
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
    const { hits, drafts, undo: files } = await call('search.replace', params);
    const sent = new Map(params.scope.drafts?.map(({ id, doc }) => [id, doc]));
    const edited = drafts.flatMap(({ id, doc: after }) => {
      const before = docOf(id)?.doc;
      // Người dùng gõ tiếp trong lúc đang thay thì giữ chữ của họ.
      return before && before === sent.get(id) ? [{ id, before, after }] : [];
    });
    for (const { id, after } of edited) editDoc(id, after);
    const done = { workspace, files, drafts: edited };
    useReplace.setState({ done });
    useSearch.setState({ skipped: {} });
    finished = performance.now();
    toast(t('Đã thay {hits} chỗ', { hits: formatNumber(hits) }), {
      kind: 'ok',
      description: outcome(files.length, edited.length, drafts.length - edited.length),
      action: { label: t('Hoàn tác'), run: () => void undoReplace(done) },
    });
  } catch (error) {
    toastError(t('Chưa thay gì'), error);
  }
  void searchNow();
}

function outcome(files: number, drafts: number, missed: number): string {
  const saved = t('{count} phần tử đã ghi vào file.', { count: formatNumber(files) });
  const open = t('{count} phần tử đang có thay đổi chưa lưu, hãy tự lưu khi xong.', {
    count: formatNumber(drafts),
  });
  const typed = t('{count} phần tử vừa được gõ thêm nên giữ nguyên.', {
    count: formatNumber(missed),
  });
  return [files > 0 && saved, drafts > 0 && open, missed > 0 && typed].filter(Boolean).join(' ');
}

/** Đưa mọi thứ về trước lần thay `wanted`, không nói lần nào thì là lần gần nhất. */
export const undoReplace = (wanted = useReplace.getState().done): Promise<void> =>
  once(async () => {
    const reason = whyNot(wanted);
    if (reason) toast(t('Không hoàn tác được lần thay này'), { description: reason });
    else if (wanted) await undo(wanted);
  });

/** Thông báo "Đã thay" còn nằm đó khi người dùng đã sang việc khác. */
function whyNot(wanted: Done | null): string | null {
  const { done } = useReplace.getState();
  if (!wanted || wanted !== done) return t('Chỉ lần thay gần nhất mới hoàn tác được.');
  if (wanted.workspace !== workspaceNow()) return t('Nó ở một workspace khác.');
  return null;
}

async function undo(done: Done): Promise<void> {
  const isSame = ({ id, after }: Done['drafts'][number]) => equal(docOf(id)?.doc, after);
  // Chữ đang sửa nằm trên bản đã thay, đưa file về như cũ thì hai bên lệch nhau.
  const isUntouched = ({ id }: ReplaceUndo) => !docOf(id)?.dirty;
  const drafts = done.drafts.filter(isSame);
  const items = done.files.filter(isUntouched);
  let changed = [
    ...done.drafts.filter((one) => !isSame(one)),
    ...done.files.filter((one) => !isUntouched(one)),
  ].map(({ id }) => id);
  const restore = (skipChanged: boolean) => call('search.restore', { items, skipChanged });
  try {
    let result = changed.length ? null : await restore(false);
    changed = [...changed, ...(result?.changed ?? [])];
    if (changed.length) {
      const ok = await confirm({
        title: t('Có phần tử đã được sửa tiếp sau khi thay'),
        message: t('{names} sẽ giữ nguyên như bây giờ. Phần còn lại trở về trước khi thay.', {
          names: listed(changed, MOST_LISTED),
        }),
        confirmLabel: t('Hoàn tác phần còn lại'),
      });
      if (!ok) return;
      result = await restore(true);
    }
    useReplace.setState({ done: null });
    if (done.workspace === workspaceNow()) for (const { id, before } of drafts) editDoc(id, before);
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
