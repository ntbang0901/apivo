import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { docOf, isTypedElsewhere, type OpenDoc, saveDoc, useDocs } from './docs';
import { writeLater } from './later';
import { useSettings } from './settings';

/** Ngừng gõ chừng này thì lưu. */
const DELAY = 1000;

/** Request chưa có chỗ trong cây, hay file vừa bị sửa từ ngoài, thì phải để người dùng quyết. */
const canSave = ({ dirty, saved, outside }: OpenDoc) => dirty && saved !== null && outside === null;

async function save(id: string): Promise<void> {
  const open = docOf(id);
  if (!open || !canSave(open) || !useSettings.getState().autoSave) return;
  try {
    await saveDoc(id);
  } catch (error) {
    toastError(t('Chưa tự lưu được'), error);
  }
}

function schedule(open: OpenDoc): void {
  if (canSave(open)) writeLater(`save ${open.id}`, DELAY, () => save(open.id));
}

/** Lưu thay người dùng khi cài đặt cho phép. Trả về hàm ngừng. */
export function startAutosave(): () => void {
  const stopDocs = useDocs.subscribe(({ docs }, before) => {
    if (!useSettings.getState().autoSave) return;
    for (const open of Object.values(docs)) {
      const changed = open.doc !== before.docs[open.id]?.doc;
      if (changed && !isTypedElsewhere(open.id)) schedule(open);
    }
  });
  const stopSettings = useSettings.subscribe(({ autoSave }, before) => {
    if (autoSave && !before.autoSave) Object.values(useDocs.getState().docs).forEach(schedule);
  });
  return () => {
    stopDocs();
    stopSettings();
  };
}
