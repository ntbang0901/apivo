import { t } from '@/i18n';
import type { TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { useRuns } from './runs';
import { stopRun } from './start';
import { isShowing } from './tab';

type Answer = 'stop' | 'keep';

/** Đóng tab của lần chạy chưa xong thì hỏi có dừng nó không. */
export async function leaveRuns(tabs: TabData[]): Promise<boolean> {
  const runs = useRuns.getState().active.filter(({ id }) => tabs.some((tab) => isShowing(tab, id)));
  if (!runs.length) return true;
  const answer = await openDialog<Answer>((close) => (
    <StillRunning name={namedOr(runs[0]?.name)} count={runs.length} close={close} />
  ));
  if (!answer) return false;
  if (answer === 'stop') for (const { id } of runs) await stopRun(id);
  return true;
}

interface Props {
  name: string;
  count: number;
  close: (answer?: Answer) => void;
}

function StillRunning({ name, count, close }: Props) {
  return (
    <Dialog
      title={
        count === 1
          ? t('“{name}” chưa chạy xong', { name })
          : t('{count} lần chạy chưa xong', { count })
      }
      description={t(
        'Để chạy tiếp ở nền thì thanh trạng thái cho thấy tiến độ, xong app sẽ báo. Dừng thì phần đã chạy vẫn còn trong Các lần chạy.',
      )}
      submitLabel={t('Chạy tiếp ở nền')}
      extra={<Button onClick={() => close('stop')}>{t('Dừng')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('keep')}
    />
  );
}
