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

/** Nửa trả lời: tin đang chảy, body, metadata, trailer và đường truyền. */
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
              ? t('Đang lấy giá trị từ kho “{store}”…', { store })
              : t('Đã gửi, đang chờ server trả lời…')
          }
        />
      </div>
    ) : (
      <EmptyState icon={SendHorizontal} title={t('Kết quả sẽ hiện ở đây')}>
        {keys && (
          <>
            {t('Bấm Gọi, hoặc')} <Kbd keys={keys} />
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
        label={t('Các mục của kết quả')}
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
