import type { ExportPlan, Selection } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';

/** Asks where to save, then writes. Returns `false` when the user changes their mind, so the dialog stays. */
export async function saveExport(
  selection: Selection,
  plan: ExportPlan,
  asZip: boolean,
): Promise<boolean> {
  const isZip = plan.archive || (asZip && plan.files.length > 1);
  const isFolder = !isZip && plan.files.length > 1;
  const name = isZip ? plan.zipName : plan.fileName;
  const path = isFolder
    ? await platform.pickFolder({ title: t('Which folder should the files go into?') })
    : await platform.pickSavePath({ title: t('Save the export'), name });
  if (!path) return false;
  // The system save dialog asked about the chosen file, but not about files inside a folder.
  const asked = !isFolder && platform.hasSystemDialogs;
  const write = (overwrite: boolean) =>
    call('export.write', { ...selection, path, asZip: isZip, overwrite });
  const { clashes } = await write(asked);
  if (clashes.length) {
    const agreed = await confirm({
      title: t('Replace {count} existing {count:file|files}?', { count: clashes.length }),
      message: clashes.join(', '),
      confirmLabel: t('Replace'),
      danger: true,
    });
    if (!agreed) return false;
    await write(true);
  }
  const first = isFolder ? `${path}/${plan.files[0]?.name}` : path;
  toast(t('Exported'), {
    kind: 'ok',
    description: path,
    action: platform.hasSystemDialogs
      ? { label: t('Open containing folder'), run: () => void platform.reveal(first) }
      : undefined,
  });
  return true;
}
