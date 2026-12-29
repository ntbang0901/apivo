import { FileUp } from 'lucide-react';
import { call, EngineError } from '@/engine/client';
import { DropHint } from '@/features/parts/DropHint';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { contributions, type FileDrop, runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { LIST, openResult, TYPE } from './tab';

/** A place still accepting dropped files when no run tab is open. */
const other = () => contributions('fileDrops').find(({ id, accepts }) => id !== LIST && accepts());

/** Opens dropped result files. Files that are not results go to whoever still accepts them. */
async function takeResults(data: DataTransfer): Promise<void> {
  if ([...data.items].some((item) => item.webkitGetAsEntry?.()?.isDirectory)) {
    other()?.take(data);
    return;
  }
  const files = [...data.files];
  const strange = new DataTransfer();
  const opened: number[] = [];
  await attempt(t("Couldn't open the results file"), async () => {
    for (const file of files) {
      const text = await file.text();
      const entry = await call('run.import', { text }).catch((error) => {
        if (error instanceof EngineError && error.code === 'refused') return null;
        throw error;
      });
      if (entry) opened.push(entry.id);
      else strange.items.add(file);
    }
  });
  const [only, ...more] = opened;
  if (more.length) runCommand('run.list');
  else if (only !== undefined) openResult(only);
  if (strange.files.length) other()?.take(strange);
}

export const resultDrop: FileDrop = {
  id: LIST,
  // Before the import dialog, which takes every kind of file.
  order: 5,
  accepts: () => {
    const { active } = useTabs.getState();
    const isHere = active?.type === TYPE || active?.type === LIST;
    return isHere && useSession.getState().phase === 'open' && !isDialogOpen();
  },
  overlay: () => (
    <DropHint icon={FileUp} title={t('Drop a results file to open it')}>
      {t('Other files are imported into the workspace as usual.')}
    </DropHint>
  ),
  take: takeResults,
};
