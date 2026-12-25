import { SendHorizontal } from 'lucide-react';
import { sentence, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Kbd } from '@/ui/Kbd';
import { Banner, EmptyState } from '@/ui/Notice';
import { SectionBar, useOpenSection } from '../parts/sections';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';

/** Kết quả của lần gửi gần nhất. Gửi lại thì kết quả cũ mờ đi chứ chưa mất. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const sections = contributions('responseSections');
  const { current, choose } = useOpenSection('response', id, sections);
  if (!report || !current) return <Nothing isSending={isSending} />;
  const { component: Current } = current;
  return (
    <div className={styles.pane} aria-busy={isSending}>
      <SectionBar
        id={id}
        label={t('Các mục của response')}
        sections={sections}
        current={current.id}
        onChange={choose}
        trailing={<Summary id={id} onNetwork={() => choose('network')} />}
      />
      {report.warnings.length > 0 && (
        <Banner kind="warn">
          {report.warnings.map((warning) => (
            <div key={warning}>{sentence(warning)}</div>
          ))}
        </Banner>
      )}
      <div className={styles.content}>
        <Current key={`${current.id} ${report.id}`} id={id} />
      </div>
    </div>
  );
}

function Nothing({ isSending }: { isSending: boolean }) {
  const keys = useShortcut('request.send');
  if (isSending) return <EmptyState title={t('Đang chờ server trả lời…')} />;
  return (
    <EmptyState icon={SendHorizontal} title={t('Response sẽ hiện ở đây')}>
      {keys && (
        <>
          {t('Bấm Gửi, hoặc')} <Kbd keys={keys} />
        </>
      )}
    </EmptyState>
  );
}
