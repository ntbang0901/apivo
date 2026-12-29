import type { UsedItem, VariableDoc, VariableUse } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { changeTogether, docOf, editDoc } from '@/state/docs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { copyValue } from '../../parts/copyValue';
import { attempt } from '../../parts/items';
import { openHit } from '../../parts/openHit';
import { scopeName } from '../../parts/secrets';
import { undoable } from '../../parts/undo';
import { type NewName, RenameDialog } from './RenameDialog';
import { UseList } from './UseList';
import { findUses, useUses } from './useUses';

/** Asks the new name, then renames the declaration and every use in one undoable action. */
export async function renameVariable(
  scope: string,
  name: string,
  suggested = name,
): Promise<boolean> {
  const chosen = await openDialog<NewName>((close) => (
    <RenameDialog
      scope={scope}
      place={scopeName(scope)}
      name={name}
      suggested={suggested}
      close={close}
    />
  ));
  if (!chosen) return false;
  const { to } = chosen;
  const done = await attempt(t("Couldn't rename the variable"), () =>
    changeTogether(async (drafts) => {
      const result = await call('variables.rename', { scope, name, ...chosen, drafts });
      return { result, items: result.items };
    }),
  );
  if (!done) return false;
  undoable(t('Renamed {name} to {to}', { name, to }), () => undoRename(done.undo), {
    description:
      done.total > 0
        ? t('{count} {count:use|uses} changed with it.', { count: formatNumber(done.total) })
        : undefined,
  });
  return true;
}

async function undoRename(undo: string): Promise<void> {
  await attempt(t("Couldn't undo"), () =>
    changeTogether(async (drafts) => {
      const list = await call('variables.undoRename', { undo, drafts });
      const items = list.map(({ id, draft, doc, revision }) => ({
        id,
        draft,
        saved: doc && revision !== null ? { doc, revision } : null,
      }));
      return { result: undefined, items };
    }),
  );
}

/**
 * The name was just edited in the table: places using the old name would lose their value unless renamed too.
 */
export async function followRename(scope: string, from: string, to: string): Promise<void> {
  const rowsOf = (name: string): VariableDoc[] => {
    const doc = docOf(scope)?.doc;
    return doc && 'variables' in doc ? doc.variables.filter((one) => one.name === name) : [];
  };
  if (rowsOf(from).length || rowsOf(to).length !== 1) return;
  const uses = await findUses({ scope, name: from }).catch(() => null);
  if (!uses?.total) return;
  const put = (before: string, after: string) =>
    editDoc<'environment'>(scope, ({ variables }) => ({
      variables: variables.map((one) => (one.name === before ? { ...one, name: after } : one)),
    }));
  const change = async () => {
    if (rowsOf(from).length || rowsOf(to).length !== 1) return;
    // The value under the new name may have been edited since, so that is the value that follows.
    const isReady = await attempt(t("Couldn't move the value to the new name"), async () => {
      const values = await call('variables.local', { scope });
      const own = values.find(({ name, removed }) => name === to && !removed);
      if (own) await copyValue(scope, own, from);
      return true;
    });
    if (!isReady) return;
    // Renaming starts from the old name at the declaration. Changing your mind midway leaves the typed name.
    put(to, from);
    if (!(await renameVariable(scope, from, to))) put(from, to);
  };
  toast(
    t('{count} {count:place still uses|places still use} {name}', {
      count: formatNumber(uses.total),
      name: from,
    }),
    {
      kind: 'warn',
      action: { label: t('Update them…'), run: () => void change() },
    },
  );
}

/** The list of every place using a variable; click to open it. */
export async function showUses(scope: string, name: string): Promise<void> {
  const isRenaming = await openDialog<boolean>((close) => (
    <Uses scope={scope} name={name} close={close} />
  ));
  if (isRenaming) await renameVariable(scope, name);
}

interface UsesProps {
  scope: string;
  name: string;
  close: (isRenaming?: boolean) => void;
}

function Uses({ scope, name, close }: UsesProps) {
  const { uses, problem } = useUses({ scope, name });
  const open = (item: UsedItem, use: VariableUse) => {
    close();
    void openHit(item, use);
  };
  return (
    <Dialog
      title={t('Uses of {name}', { name })}
      description={
        uses &&
        (uses.total > 0
          ? t('{count} {count:use|uses} of the variable declared in {place}.', {
              count: formatNumber(uses.total),
              place: scopeName(scope),
            })
          : t('Nothing uses this variable yet.'))
      }
      size="md"
      onClose={() => close()}
      extra={<Button onClick={() => close(true)}>{t('Rename…')}</Button>}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {uses && uses.items.length > 0 && <UseList items={uses.items} name={name} onOpen={open} />}
    </Dialog>
  );
}
