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
import { Switch } from '@/ui/Toggle';
import { Group, Line, SwitchLine } from '../Line';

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
  const usage = useUsage();
  const [keep, setKeep] = useState<number | null>(history.keep);
  const change = (some: Partial<HistorySettings>) =>
    changeSettings({ history: { ...history, ...some } });
  return (
    <>
      <Group>
        <SwitchLine>
          <Switch
            label={t('Ghi lại mỗi lần gửi')}
            hint={t(
              'Chỉ nằm trên máy này. Biến bí mật và mật khẩu trong request được che trước khi ghi.',
            )}
            checked={history.enabled}
            onChange={(enabled) => change({ enabled })}
          />
        </SwitchLine>
        <SwitchLine>
          <Switch
            label={t('Giữ cả body của response')}
            hint={t(
              'Body được ghi nguyên văn. Nếu server trả về token hay dữ liệu riêng thì chúng cũng nằm trong lịch sử. Tắt đi thì chỉ giữ mã trạng thái và header.',
            )}
            checked={history.saveResponses}
            disabled={!history.enabled}
            onChange={(saveResponses) => change({ saveResponses })}
          />
        </SwitchLine>
        <Line
          title={t('Body lớn nhất được giữ')}
          hint={t('Lớn hơn thì chỉ giữ mã trạng thái và header. Để 0 là không giới hạn.')}
        >
          <NumberField
            label={t('Body lớn nhất được giữ')}
            showLabel={false}
            value={history.maxResponseMb}
            onChange={(maxResponseMb) => change({ maxResponseMb: maxResponseMb ?? 0 })}
            unit="MB"
          />
        </Line>
        <Line
          title={t('Số lần gửi được giữ')}
          hint={t('Cũ hơn thì tự xóa, trừ những lần đã ghim.')}
        >
          <NumberField
            label={t('Số lần gửi được giữ')}
            showLabel={false}
            min={1}
            value={keep}
            placeholder={String(history.keep)}
            onChange={(next) => {
              setKeep(next);
              // Ô đang trống là người dùng đang gõ dở, chưa phải muốn bỏ hết lịch sử.
              if (next !== null) change({ keep: next });
            }}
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
