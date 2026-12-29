import { ScrollText } from 'lucide-react';
import { APP_NAME, OLD_NAME } from '@/brand/name';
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

/** Responses kept from before the app was renamed carry the header under the earlier name. */
const MARKS = [APP_NAME, OLD_NAME].map((name) => `x-${name}-mock`);

/** Header values the mock adds to each response: the run, then the call number. */
const markOf = (report: SendReport | undefined): string | undefined =>
  report?.response?.headers.find(({ name }) => MARKS.includes(name.toLowerCase()))?.value;

export const useFromMock = (id: string): boolean =>
  useSends(({ reports }) => markOf(reports[id]) !== undefined);

/** Which example the mock picked for this response, and why. */
export function MockResponse({ id }: { id: string }) {
  const mark = useSends(({ reports }) => markOf(reports[id])) ?? '';
  const [run = 0, seq = 0] = mark.split('-').map(Number);
  // The run number is 0 when the mock does not log into the app, for example when run from the command line.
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
  // The log is written in batches, so a call just made may arrive a little late.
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
          <dt>{t('Example')}</dt>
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
