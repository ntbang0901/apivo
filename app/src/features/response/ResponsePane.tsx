import { SendHorizontal } from 'lucide-react';
import { sentence, t } from '@/i18n';
import { contributions, type EditorSection } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { useSection } from '@/state/sections';
import { useSends } from '@/state/send';
import { Kbd } from '@/ui/Kbd';
import { Banner, EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import styles from './ResponsePane.module.css';
import { Summary } from './Summary';

/** Kết quả của lần gửi gần nhất. Gửi lại thì kết quả cũ mờ đi chứ chưa mất. */
export function ResponsePane({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  const sections = contributions('responseSections');
  const [wanted, choose] = useSection('response', id, 'body');
  const current = sections.find((section) => section.id === wanted) ?? sections[0];
  if (!report || !current) return <Nothing isSending={isSending} />;
  const { component: Current } = current;
  return (
    <div className={styles.pane} aria-busy={isSending}>
      <Tabs id={id} sections={sections} current={current.id} onChange={choose} />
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

interface TabsProps {
  id: string;
  sections: EditorSection[];
  current: string;
  onChange: (section: string) => void;
}

function Tabs({ id, sections, current, onChange }: TabsProps) {
  // Danh sách mục cố định từ lúc app mở, nên số hook gọi ở đây không đổi giữa các lần vẽ.
  const marks = sections.map(({ useMark }) => useMark?.(id));
  return (
    <SectionTabs
      label={t('Các mục của response')}
      value={current}
      onChange={onChange}
      sections={sections.map((section, index) => {
        const mark = marks[index];
        return {
          id: section.id,
          label: section.title(),
          count: typeof mark === 'boolean' ? undefined : mark,
          marked: mark === true,
        };
      })}
      trailing={<Summary id={id} onNetwork={() => onChange('network')} />}
    />
  );
}
