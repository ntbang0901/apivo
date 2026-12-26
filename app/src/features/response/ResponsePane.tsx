import { SendHorizontal } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { contributions, sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { LongText } from '@/ui/LongText';
import { Banner, EmptyState } from '@/ui/Notice';
import { SectionBar, useOpenSection } from '../parts/sections';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';
import { Warnings } from './Warnings';

/** Kết quả của lần gửi gần nhất. Gửi lại thì kết quả cũ mờ đi chứ chưa mất. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const sections = sectionsFor('responseSections', 'request');
  const { current, choose } = useOpenSection('response', id, sections);
  if (!report || !current) {
    return (
      <div className={styles.pane}>
        <Notices id={id} />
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
            {contributions('responseTools').map(({ id: tool, component: Tool }) => (
              <Tool key={tool} id={id} />
            ))}
          </>
        }
      />
      <Notices id={id} />
      <Warnings id={id} report={report} />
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

function Notices({ id }: { id: string }) {
  return contributions('responseNotices').map(({ id: notice, component: Notice }) => (
    <Notice key={notice} id={id} />
  ));
}

function Nothing({ id, isSending }: { id: string; isSending: boolean }) {
  const keys = useShortcut('request.send');
  if (isSending) return <EmptyState title={t('Đang chờ server trả lời…')} />;
  return (
    <EmptyState
      icon={SendHorizontal}
      title={t('Response sẽ hiện ở đây')}
      actions={contributions('emptyResponses').map(({ id: offer, component: Offer }) => (
        <Offer key={offer} id={id} />
      ))}
    >
      {keys && (
        <>
          {t('Bấm Gửi, hoặc')} <Kbd keys={keys} />
        </>
      )}
    </EmptyState>
  );
}
