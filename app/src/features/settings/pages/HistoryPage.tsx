import { Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { HistorySettings, HistoryUsage } from '@/engine/api';
import { call } from '@/engine/client';
import { clearHistory } from '@/features/parts/history';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { onEngine } from '@/state/events';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { NumberField } from '@/ui/TextField';
import { titleOf } from '../catalog';
import { FlagLine, Group, Line } from '../Line';
import { useTypedNumber } from '../useTypedNumber';

/** Số lần gửi đang giữ và dung lượng của chúng, luôn khớp với lúc đang xem. */
function useUsage(): HistoryUsage | null {
  const [usage, setUsage] = useState<HistoryUsage | null>(null);
  useEffect(() => {
    const read = () => void call('history.usage').then(setUsage, () => setUsage(null));
    read();
    const stops = [onEngine('historyAdded', read), onEngine('historyChanged', read)];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);
  return usage;
}

export function HistoryPage() {
  const history = useSettings((settings) => settings.history);
  const runs = useSettings((settings) => settings.runs);
  const usage = useUsage();
  const change = (some: Partial<HistorySettings>) =>
    changeSettings({ history: { ...useSettings.getState().history, ...some } });
  const keep = useTypedNumber(history.keep, (keep) => change({ keep }));
  const keepRuns = useTypedNumber(runs.keep, (keep) => changeSettings({ runs: { keep } }));
  const changes = useSettings((settings) => settings.changes);
  const keepChanges = useTypedNumber(changes.keep, (keep) =>
    changeSettings({ changes: { ...useSettings.getState().changes, keep } }),
  );
  const keepDays = useTypedNumber(changes.days, (days) =>
    changeSettings({ changes: { ...useSettings.getState().changes, days } }),
  );
  const mocks = useSettings((settings) => settings.mocks);
  const keepMocks = useTypedNumber(mocks.keep, (keep) => changeSettings({ mocks: { keep } }));
  return (
    <>
      <Group>
        <FlagLine
          of="history.enabled"
          hint={t(
            'Chỉ nằm trên máy này. Biến bí mật và mật khẩu trong request được che trước khi ghi. Tắt đi thì kết quả chạy collection vẫn được giữ, theo mục “Số lần chạy collection được giữ” ở dưới.',
          )}
        />
        <FlagLine
          of="history.saveResponses"
          hint={t(
            'Body được ghi nguyên văn. Nếu server trả về token hay dữ liệu riêng thì chúng cũng nằm trong lịch sử. Tắt đi thì chỉ giữ mã trạng thái, header và kết quả kiểm tra.',
          )}
        />
        <Line
          of="history.maxResponseMb"
          hint={t('Lớn hơn thì không giữ body. Để 0 là không giới hạn.')}
        >
          <NumberField
            label={titleOf('history.maxResponseMb')}
            showLabel={false}
            value={history.maxResponseMb}
            onChange={(maxResponseMb) => change({ maxResponseMb: maxResponseMb ?? 0 })}
            unit="MB"
          />
        </Line>
        <Line of="history.keep" hint={t('Cũ hơn thì tự xóa, trừ những lần đã ghim.')}>
          <NumberField
            label={titleOf('history.keep')}
            showLabel={false}
            min={1}
            placeholder={String(history.keep)}
            {...keep}
          />
        </Line>
      </Group>
      <Group title={t('Chạy collection')}>
        <Line
          of="runs.keep"
          hint={t('Cũ hơn thì tự xóa. Body của response theo hai mục về body ở trên.')}
        >
          <NumberField
            label={titleOf('runs.keep')}
            showLabel={false}
            min={1}
            placeholder={String(runs.keep)}
            {...keepRuns}
          />
        </Line>
      </Group>
      <Group title={t('Lịch sử thay đổi')}>
        <Line of="changes.keep" hint={t('Bản app tự giữ trên máy này. Để 0 là không giới hạn.')}>
          <NumberField
            label={titleOf('changes.keep')}
            showLabel={false}
            placeholder={String(changes.keep)}
            {...keepChanges}
          />
        </Line>
        <Line of="changes.days" hint={t('Cũ hơn thì tự xóa khi mở workspace. Để 0 là giữ mãi.')}>
          <NumberField
            label={titleOf('changes.days')}
            showLabel={false}
            placeholder={String(changes.days)}
            unit={t('ngày')}
            {...keepDays}
          />
        </Line>
      </Group>
      <Group title="Mock">
        <Line of="mocks.keep" hint={t('Tính riêng cho từng mock. Cũ hơn thì xóa cùng log của nó.')}>
          <NumberField
            label={titleOf('mocks.keep')}
            showLabel={false}
            min={1}
            placeholder={String(mocks.keep)}
            {...keepMocks}
          />
        </Line>
      </Group>
      <Group title={t('Đang giữ')}>
        <Line
          title={t('Lịch sử của workspace này')}
          hint={
            usage &&
            t('{count} lần gửi, {kept} lần đã ghim, chiếm {size}', {
              count: usage.count,
              kept: usage.kept,
              size: formatBytes(usage.bytes),
            })
          }
        >
          <Button icon={Trash2} onClick={() => void clearHistory()}>
            {t('Xóa hết…')}
          </Button>
        </Line>
      </Group>
    </>
  );
}
