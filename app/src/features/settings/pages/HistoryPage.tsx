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
            'Stays on this machine. Secret variables and passwords in the request are masked before they are written. Turning it off still keeps collection run results, as set in “Number of collection runs to keep” below.',
          )}
        />
        <FlagLine
          of="history.saveResponses"
          hint={t(
            'Bodies are stored as they are. If the server returns tokens or private data, those are in the history too. Turn this off to keep only the status, headers and test results.',
          )}
        />
        <Line
          of="history.maxResponseMb"
          hint={t('Anything larger is kept without its body. 0 means no limit.')}
        >
          <NumberField
            label={titleOf('history.maxResponseMb')}
            showLabel={false}
            value={history.maxResponseMb}
            onChange={(maxResponseMb) => change({ maxResponseMb: maxResponseMb ?? 0 })}
            unit="MB"
          />
        </Line>
        <Line of="history.keep" hint={t('Older ones are deleted, except the pinned ones.')}>
          <NumberField
            label={titleOf('history.keep')}
            showLabel={false}
            min={1}
            placeholder={String(history.keep)}
            {...keep}
          />
        </Line>
      </Group>
      <Group title={t('Collection runs')}>
        <Line
          of="runs.keep"
          hint={t('Older ones are deleted. Response bodies follow the two body settings above.')}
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
      <Group title={t('Change history')}>
        <Line of="changes.keep" hint={t('Copies the app keeps on this machine. 0 means no limit.')}>
          <NumberField
            label={titleOf('changes.keep')}
            showLabel={false}
            placeholder={String(changes.keep)}
            {...keepChanges}
          />
        </Line>
        <Line
          of="changes.days"
          hint={t('Older ones are removed when the workspace is opened. 0 keeps them forever.')}
        >
          <NumberField
            label={titleOf('changes.days')}
            showLabel={false}
            placeholder={String(changes.days)}
            unit={t('days')}
            {...keepDays}
          />
        </Line>
      </Group>
      <Group title="Mock">
        <Line of="mocks.keep" hint={t('Counted per mock. Older runs are deleted with their logs.')}>
          <NumberField
            label={titleOf('mocks.keep')}
            showLabel={false}
            min={1}
            placeholder={String(mocks.keep)}
            {...keepMocks}
          />
        </Line>
      </Group>
      <Group title={t('Stored now')}>
        <Line
          title={t("This workspace's history")}
          hint={
            usage &&
            t('{count} {count:send|sends}, {kept} pinned, {size}', {
              count: usage.count,
              kept: usage.kept,
              size: formatBytes(usage.bytes),
            })
          }
        >
          <Button icon={Trash2} onClick={() => void clearHistory()}>
            {t('Clear all…')}
          </Button>
        </Line>
      </Group>
    </>
  );
}
