import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { docOf, type OpenDoc, saveDoc, useDocs } from './docs';
import { useSettings } from './settings';

/** Ngừng gõ chừng này thì lưu. */
const DELAY = 1000;

/** Request chưa có chỗ trong cây, hay file vừa bị sửa từ ngoài, thì phải để người dùng quyết. */
const canSave = ({ dirty, saved, outside }: OpenDoc) => dirty && saved !== null && outside === null;

/** Lưu thay người dùng khi cài đặt cho phép. Trả về hàm ngừng. */
export function startAutosave(): () => void {
  const waiting = new Map<string, ReturnType<typeof setTimeout>>();

  const save = async (id: string) => {
    waiting.delete(id);
    const open = docOf(id);
    if (!open || !canSave(open) || !useSettings.getState().autoSave) return;
    try {
      await saveDoc(id);
    } catch (error) {
      toastError(t('Chưa tự lưu được'), error);
    }
  };
  const schedule = (open: OpenDoc) => {
    if (!canSave(open)) return;
    clearTimeout(waiting.get(open.id));
    waiting.set(
      open.id,
      setTimeout(() => void save(open.id), DELAY),
    );
  };

  const stopDocs = useDocs.subscribe(({ docs }, before) => {
    if (!useSettings.getState().autoSave) return;
    for (const open of Object.values(docs)) {
      if (open.doc !== before.docs[open.id]?.doc) schedule(open);
    }
  });
  const stopSettings = useSettings.subscribe(({ autoSave }, before) => {
    if (autoSave && !before.autoSave) Object.values(useDocs.getState().docs).forEach(schedule);
  });
  return () => {
    stopDocs();
    stopSettings();
    for (const timer of waiting.values()) clearTimeout(timer);
  };
}
