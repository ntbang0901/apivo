import { SendHorizontal } from 'lucide-react';
import { t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { useSlow } from '@/ui/delay';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { NoAnswerBanner } from '../parts/NoAnswerBanner';
import { SectionBar, useOpenSection } from '../parts/sections';
import { CutNotice } from './CutNotice';
import { LiveResponse } from './live/LiveResponse';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';
import { Waiting } from './Waiting';
import { Warnings } from './Warnings';

/** Kết quả của lần gửi gần nhất. Gửi lại thì kết quả cũ mờ đi chứ chưa mất. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const receiving = useSends((state) => state.receiving[id]);
  const sections = sectionsFor('responseSections', 'request');
  const { current, choose } = useOpenSection('response', id, sections);
  if (receiving) {
    return (
      <div className={styles.pane}>
        <Safe place="response:live" of={receiving.id}>
          <LiveResponse key={receiving.id} id={id} />
        </Safe>
      </div>
    );
  }
  if (!report || !current) {
    return (
      <div className={styles.pane}>
        <Parts of="responseNotices" id={id} />
        <Nothing id={id} isSending={isSending} />
      </div>
    );
  }
  const { component: Current } = current;
  return (
    <div className={styles.pane} aria-busy={isSending}>
      <SectionBar
        id={id}
        row="answer"
        label={t('Các mục của response')}
        sections={sections}
        current={current.id}
        onChange={choose}
        trailing={
          <>
            <Summary id={id} onNetwork={() => choose('network')} />
            <Parts of="responseTools" id={id} />
          </>
        }
      />
      <Parts of="responseNotices" id={id} />
      <Warnings id={id} report={report} />
      {report.response && <CutNotice response={report.response} />}
      {/* Mục body đã tự nói. */}
      {current.id !== 'body' && <NoAnswerBanner report={report} onFix={() => choose('body')} />}
      <div className={styles.content}>
        <Safe place={`response:${current.id}`} of={report.id}>
          <Current key={`${current.id} ${report.id}`} id={id} />
        </Safe>
      </div>
    </div>
  );
}

function Nothing({ id, isSending }: { id: string; isSending: boolean }) {
  const keys = useShortcut('request.send');
  const isSlow = useSlow(isSending);
  if (isSlow) {
    return (
      <div role="status" className={styles.sending}>
        <Waiting id={id} />
      </div>
    );
  }
  return (
    <EmptyState
      icon={SendHorizontal}
      title={t('Response sẽ hiện ở đây')}
      actions={<Parts of="emptyResponses" id={id} />}
    >
      {keys && (
        <>
          {t('Bấm Gửi, hoặc')} <Kbd keys={keys} />
        </>
      )}
    </EmptyState>
  );
}
