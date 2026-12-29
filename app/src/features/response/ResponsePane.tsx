import { t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { useSlow } from '@/ui/delay';
import { ProgressBar } from '@/ui/ProgressBar';
import { NoAnswerBanner } from '../parts/NoAnswerBanner';
import { ResponseHeader } from '../parts/responseHeader/ResponseHeader';
import { useOpenSection } from '../parts/sections';
import { cancel } from '../request/UrlBar';
import { ViewBar } from './body/ViewBar';
import { CutNotice } from './CutNotice';
import { useKeepFocus } from './keepFocus';
import { LiveResponse } from './live/LiveResponse';
import { NoResponse } from './NoResponse';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';
import { useUndoKey } from './undoKey';
import { Warnings } from './Warnings';

/** The latest send's result. Sending again fades the old result rather than removing it. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const receiving = useSends((state) => state.receiving[id]);
  const sections = sectionsFor('responseSections', 'request');
  const { current, choose } = useOpenSection('response', id, sections);
  const isSlow = useSlow(isSending);
  useUndoKey();
  const focus = useKeepFocus();
  // One progress line for sending and receiving, so it does not restart midway. An event stream may never
  // end, and each arriving event already shows it is receiving.
  const bar = <ProgressBar busy={isSending && !receiving?.events} />;
  if (receiving) {
    return (
      <div className={styles.pane} {...focus}>
        {bar}
        <Safe place="response:live" of={receiving.id}>
          <LiveResponse key={receiving.id} id={id} sections={sections} />
        </Safe>
      </div>
    );
  }
  if (!report || !current) {
    return (
      <div className={styles.pane} {...focus}>
        {bar}
        <NoResponse id={id} isSlow={isSlow} />
      </div>
    );
  }
  const { component: Current } = current;
  const parent = sections.find((section) => section.id === current.under);
  return (
    <div className={styles.pane} aria-busy={isSending} {...focus}>
      {bar}
      <ResponseHeader
        id={id}
        row="answer"
        label={t('Response sections')}
        sections={sections}
        current={current.id}
        onChange={choose}
        tools={<Parts of="responseTools" id={id} side="left" />}
      >
        <Summary id={id} onNetwork={() => choose('network')}>
          <Parts of="responseTools" id={id} side="right" />
        </Summary>
      </ResponseHeader>
      <Parts of="responseNotices" id={id} />
      <Warnings id={id} report={report} />
      {report.response && <CutNotice response={report.response} />}
      {parent && <ViewBar parent={parent} current={current} onChange={choose} />}
      {/* The body section already says it. */}
      {current.id !== 'body' && <NoAnswerBanner report={report} onFix={() => choose('body')} />}
      <div className={styles.content}>
        <Safe place={`response:${current.id}`} of={report.id}>
          <Current key={`${current.id} ${report.id}`} id={id} />
        </Safe>
      </div>
      {/* Outside the faded part, so it can still be clicked and read. */}
      {isSlow && (
        <div className={styles.stop}>
          <Button size="sm" onClick={() => void cancel(id)}>
            {t('Cancel request')}
          </Button>
        </div>
      )}
    </div>
  );
}
