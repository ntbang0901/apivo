import { ScrollText } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { useSends } from '@/state/send';
import { nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import styles from './ResponsePart.module.css';
import { showCall } from './state';
import { useVersion } from './useVersion';

/** Giá trị header mock gắn vào mỗi câu trả lời: lần chạy rồi tới số thứ tự lời gọi. */
const markOf = (report: SendReport | undefined): string | undefined =>
  report?.response?.headers.find(({ name }) => name.toLowerCase() === 'x-s1post-mock')?.value;

export const useFromMock = (id: string): boolean =>
  useSends(({ reports }) => markOf(reports[id]) !== undefined);

/** Mock đã chọn ví dụ nào cho response này, và vì sao. */
export function MockResponse({ id }: { id: string }) {
  const mark = useSends(({ reports }) => markOf(reports[id])) ?? '';
  const [run = 0, seq = 0] = mark.split('-').map(Number);
  // Số lần chạy là 0 khi mock không ghi nhật ký vào app, ví dụ chạy bằng dòng lệnh.
  if (!run) {
    return (
      <p className={styles.note}>
        {t(
          'This response came from a mock running on the command line, its log is in that terminal window.',
        )}
      </p>
    );
  }
  return <Logged run={run} seq={seq} />;
}

function Logged({ run, seq }: { run: number; seq: number }) {
  // Nhật ký ghi theo từng đợt, nên lời gọi vừa xong có thể tới chậm một chút.
  const version = useVersion('mockCalls');
  const { value, problem } = useRefreshed(`${run} ${seq} ${version}`, () =>
    call('mock.call', { run, seq }),
  );
  if (!value) return problem ? <Banner kind="warn">{problem}</Banner> : null;
  const { call: record, mock } = value;
  const node = nodeOf(mock);
  return (
    <Safe place="mock:response">
      <div className={styles.part}>
        <dl className={styles.facts}>
          <dt>Mock</dt>
          <dd>{node ? nameOf(node) : t('Mock was deleted')}</dd>
          <dt>{t('Examples')}</dt>
          <dd>
            {record.example ? <ItemName name={record.example.name} /> : t('No example matched')}
          </dd>
          <dt>{t('Scenario')}</dt>
          <dd>{record.scenario}</dd>
          {record.fault && (
            <>
              <dt>{t('Fault')}</dt>
              <dd>{record.fault}</dd>
            </>
          )}
          {record.score !== null && (
            <>
              <dt>{t('Match score')}</dt>
              <dd>{record.score}</dd>
            </>
          )}
        </dl>
        {record.note && <p className={styles.note}>{sentence(record.note)}</p>}
        {node && (
          <Button size="sm" icon={ScrollText} onClick={() => showCall(mock, run, seq)}>
            {t('View in the mock log')}
          </Button>
        )}
      </div>
    </Safe>
  );
}
