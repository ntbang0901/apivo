import { SendHorizontal } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { contributions } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { useSlow } from '@/ui/delay';
import { Kbd } from '@/ui/Kbd';
import { LongText } from '@/ui/LongText';
import { Banner, EmptyState } from '@/ui/Notice';
import { SectionBar, useOpenSection } from '../parts/sections';
import { CutNotice } from './CutNotice';
import { LiveResponse } from './live/LiveResponse';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';
import { Warnings } from './Warnings';

/** Kết quả của lần gửi gần nhất. Gửi lại thì kết quả cũ mờ đi chứ chưa mất. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const receiving = useSends((state) => state.receiving[id]);
  const sections = contributions('responseSections');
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
      {/* Mục body đã nói đủ, còn ở mục khác thì không ai biết vì sao nó trống. */}
      {current.id !== 'body' && <Problem report={report} onFix={() => choose('body')} />}
      <div className={styles.content}>
        <Safe place={`response:${current.id}`} of={report.id}>
          <Current key={`${current.id} ${report.id}`} id={id} />
        </Safe>
      </div>
    </div>
  );
}

function Problem({ report, onFix }: { report: SendReport; onFix: () => void }) {
  if (report.response || !report.error) return null;
  return (
    <Banner
      kind="error"
      actions={
        <Button size="sm" onClick={onFix}>
          {t('Xem cách sửa')}
        </Button>
      }
    >
      <LongText text={sentence(report.error.message)} limit={240} />
    </Banner>
  );
}

function Nothing({ id, isSending }: { id: string; isSending: boolean }) {
  const keys = useShortcut('request.send');
  const isSlow = useSlow(isSending);
  if (isSlow) {
    return (
      <div role="status" className={styles.sending}>
        <EmptyState title={t('Đã gửi, đang chờ server trả lời…')} />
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
