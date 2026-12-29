import { openDialog } from '@/ui/dialogs';
import { CreateWorkspace } from './CreateWorkspace';
import type { Source } from './Sources';

export { pickAndOpen } from '@/state/opening';

/**
 * The create workspace dialog. `source` is the preselected kind, for example the playground template.
 * `importWith` is the command opening the import when "From another app" is chosen.
 */
export async function startCreating(
  source: Source = 'empty',
  importWith = 'import.migrate',
): Promise<void> {
  await openDialog((close) => (
    <CreateWorkspace initial={source} importWith={importWith} close={close} />
  ));
}
