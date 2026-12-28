import type { ExportPlan, Selection } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';

/** Hỏi chỗ lưu rồi ghi. Trả về `false` khi người dùng đổi ý, để hộp thoại còn nguyên. */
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
  // Hộp lưu của hệ điều hành đã hỏi về đúng file được chọn, còn file trong thư mục thì chưa.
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
