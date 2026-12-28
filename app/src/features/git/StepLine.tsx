import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import { stop } from './actions';
import { type Step, useGit } from './state';

const STEPS: Record<Step, () => string> = {
  init: () => t('Đang khởi tạo…'),
  commit: () => t('Đang commit…'),
  pull: () => t('Đang lấy về…'),
  push: () => t('Đang đẩy lên…'),
  fetch: () => t('Đang hỏi remote…'),
  switch: () => t('Đang chuyển nhánh…'),
  discard: () => t('Đang bỏ thay đổi…'),
  merge: () => t('Đang ghép…'),
  branch: () => t('Đang xóa hay tạo lại nhánh…'),
};

/** Steps that may talk to a remote, so they can hang and the engine lets go of them. */
const STOPPABLE: Step[] = ['pull', 'push', 'fetch', 'branch'];

/** What git is doing right now, with a way out when it waits for a remote. */
export function StepLine({ className }: { className?: string | undefined }) {
  const { busy, job } = useGit();
  if (!busy) return null;
  return (
    <BusyLine
      size={13}
      className={className}
      actions={
        job &&
        STOPPABLE.includes(busy) && (
          <Button size="sm" variant="ghost" onClick={stop}>
            {t('Dừng')}
          </Button>
        )
      }
    >
      {STEPS[busy]()}
    </BusyLine>
  );
}
