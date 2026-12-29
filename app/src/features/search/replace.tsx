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
  /** The old content of items written to file. */
  files: ReplaceUndo[];
  /** Unsaved edits that changed. */
  drafts: { id: string; before: Doc; after: Doc }[];
}

const useReplace = create<{ done: Done | null; working: boolean }>(() => ({
  done: null,
  working: false,
}));
const workspaceNow = () => useSession.getState().workspace?.id;

export const useIsReplacing = (): boolean => useReplace(({ working }) => working);

/** Pressing repeatedly does it once. */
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
  brokenJson: () => t('the JSON body will no longer be valid'),
  emptyName: () => t('the name will be empty'),
  emptyAddress: () => t('the address will be empty'),
  emptyVariable: () => t('a variable will have no name'),
  sameVariable: () => t('two variables will share a name'),
};

const MOST_LISTED = 8;

/** Asks again when replacing would corrupt something, or touch places the user has not seen. */
async function agreed({ hits, warnings, renamed }: ReplacePlan, unseen: number): Promise<boolean> {
  if (!warnings.length && !renamed.length && !unseen) return true;
  const more = warnings.length - MOST_LISTED;
  const answer = await openDialog<boolean>((close) => (
    <Dialog
      title={t('Replace {hits} {hits:match|matches}?', { hits: formatNumber(hits) })}
      submitLabel={t('Replace anyway')}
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
            {more > 0 && (
              <li>
                {t('and {count} more {count:warning|warnings}', { count: formatNumber(more) })}
              </li>
            )}
          </ul>
        )}
        {renamed.length > 0 && <Renamed list={renamed} onLeave={() => close(false)} />}
        {unseen > 0 && (
          <p>
            {t('{count} of them {count:is|are} not shown in the list.', {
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

/** Replacing text only renames where it is declared; renaming uses too has its own action. */
function Renamed({ list, onLeave }: RenamedProps) {
  const { rename } = variableTools();
  return (
    <>
      <p>
        {t(
          '{count} {count:variable gets|variables get} a new name. Places that use the old name in curly braces will not follow, unless they are also in these results.',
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
                {t('Rename everywhere…')}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** If replacing finished before the second click of a double click, that click no longer means replace. */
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
      // If the user typed on while replacing, keep their text.
      return before && before === sent.get(id) ? [{ id, before, after }] : [];
    });
    for (const { id, after } of edited) editDoc(id, after);
    const done = { workspace, files, drafts: edited };
    useReplace.setState({ done });
    useSearch.setState({ skipped: {} });
    finished = performance.now();
    toast(t('Replaced {hits} {hits:match|matches}', { hits: formatNumber(hits) }), {
      kind: 'ok',
      description: outcome(files.length, edited.length, drafts.length - edited.length),
      action: { label: t('Undo'), run: () => void undoReplace(done) },
    });
  } catch (error) {
    toastError(t('Nothing was replaced'), error);
  }
  void searchNow();
}

function outcome(files: number, drafts: number, missed: number): string {
  const saved = t('{count} {count:item|items} written to file.', { count: formatNumber(files) });
  const open = t('{count} {count:item has|items have} unsaved changes, save when you are ready.', {
    count: formatNumber(drafts),
  });
  const typed = t('{count} {count:item was|items were} edited meanwhile and left alone.', {
    count: formatNumber(missed),
  });
  return [files > 0 && saved, drafts > 0 && open, missed > 0 && typed].filter(Boolean).join(' ');
}

/** Takes everything back to before the replace `wanted`, or the latest when unspecified. */
export const undoReplace = (wanted = useReplace.getState().done): Promise<void> =>
  once(async () => {
    const reason = whyNot(wanted);
    if (reason) toast(t("Can't undo this replace"), { description: reason });
    else if (wanted) await undo(wanted);
  });

/** The "Replaced" notice stays after the user moved on. */
function whyNot(wanted: Done | null): string | null {
  const { done } = useReplace.getState();
  if (!wanted || wanted !== done) return t('Only the latest replace can be undone.');
  if (wanted.workspace !== workspaceNow()) return t('It was made in another workspace.');
  return null;
}

async function undo(done: Done): Promise<void> {
  const isSame = ({ id, after }: Done['drafts'][number]) => equal(docOf(id)?.doc, after);
  // Unsaved text sits on the replaced version; reverting the file would make the two disagree.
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
        title: t('Some items were edited after the replace'),
        message: t('{names} will stay as they are now. The rest goes back to before the replace.', {
          names: listed(changed, MOST_LISTED),
        }),
        confirmLabel: t('Undo the rest'),
      });
      if (!ok) return;
      result = await restore(true);
    }
    useReplace.setState({ done: null });
    if (done.workspace === workspaceNow()) for (const { id, before } of drafts) editDoc(id, before);
    toast(t('Replace undone'), {
      kind: 'ok',
      description: t('{count} {count:item|items} restored.', {
        count: formatNumber((result?.restored ?? 0) + drafts.length),
      }),
    });
  } catch (error) {
    toastError(t("Couldn't undo"), error);
  }
}
