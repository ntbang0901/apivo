import type { SpecApplied, SpecApplyParams } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';

async function undo(id: string, workspace: string | null): Promise<void> {
  // The button may outlive the workspace it was made in.
  if (workspace !== currentWorkspace()) return;
  try {
    await call('spec.undo', { id });
    toast(t('The update was undone'), { kind: 'ok' });
  } catch (error) {
    toastError(t("Couldn't undo the update"), error);
  }
}

function tell(
  done: SpecApplied,
  order: Required<SpecApplyParams>,
  undecided: number,
  workspace: string | null,
): void {
  const count = done.updated + done.added;
  const title = count
    ? t('Updated {count} {count:request|requests}', { count })
    : order.keep.length
      ? t('Your versions are kept')
      : order.leaveOut.length
        ? t('These operations will not be offered again')
        : null;
  if (!title) return;
  toast(title, {
    kind: 'ok',
    action: { label: t('Undo'), run: () => void undo(done.undo, workspace) },
    ...(undecided && {
      description: t('{count} {count:decision is|decisions are} still open.', { count: undecided }),
    }),
  });
}

/**
 * Applies and says what happened, with the `undecided` places nobody chose in. `again` reopens the
 * comparison for what was left alone.
 */
export async function apply(
  order: Required<SpecApplyParams>,
  undecided: number,
  again: () => void,
): Promise<void> {
  const workspace = currentWorkspace();
  const done = await call('spec.apply', order);
  tell(done, order, undecided, workspace);
  if (done.stale.length) {
    toast(t('Changed since the comparison. Compare again.'), {
      description: done.stale.join(', '),
      kind: 'warn',
      action: { label: t('Compare again'), run: again },
      timeout: 20_000,
    });
  }
}
