import { SendHorizontal } from 'lucide-react';
import { t } from '@/i18n';
import { sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { useSlow } from '@/ui/delay';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { NoAnswerBanner } from '../../parts/NoAnswerBanner';
import { ResponseHeader } from '../../parts/responseHeader/ResponseHeader';
import { useOpenSection } from '../../parts/sections';
import { useCalls } from '../calls';
import styles from './Answer.module.css';
import { Outcome } from './Outcome';
import { Status } from './Status';

/** The response half: streaming messages, body, metadata, trailers and network. */
export function GrpcAnswer({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const running = useCalls((state) => state.running[id]);
  const store = useSends((state) => state.sending[id]?.stores?.[0]);
  const sections = sectionsFor('responseSections', 'grpc');
  const { current, choose } = useOpenSection('grpc-response', id, sections);
  const keys = useShortcut('request.send');
  const isSlow = useSlow(!!running);
  if (!current) {
    return isSlow ? (
      <div role="status" className={styles.stream}>
        <EmptyState
          title={
            store
              ? t('Reading a value from “{store}”…', { store })
              : t('Sent. Waiting for the server…')
          }
        />
      </div>
    ) : (
      <EmptyState icon={SendHorizontal} title={t('The result will appear here')}>
        {keys && (
          <>
            {t('Click Invoke, or press')} <Kbd keys={keys} />
          </>
        )}
      </EmptyState>
    );
  }
  const { component: Current } = current;
  return (
    <div className={styles.pane} aria-busy={!!running}>
      <ResponseHeader
        id={id}
        row="answer"
        label={t('Result sections')}
        sections={sections}
        current={current.id}
        onChange={choose}
      >
        <Status id={id} />
      </ResponseHeader>
      <Outcome id={id} />
      {report && current.id !== 'grpc-body' && (
        <NoAnswerBanner report={report} onFix={() => choose('grpc-body')} />
      )}
      <div className={styles.content}>
        <Safe place={`response:${current.id}`} of={report?.id}>
          <Current key={`${current.id} ${report?.id ?? running?.send}`} id={id} />
        </Safe>
      </div>
    </div>
  );
}
