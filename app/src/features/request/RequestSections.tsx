import { t } from '@/i18n';
import { contributions, type EditorSection } from '@/shell/registry';
import { useSection } from '@/state/sections';
import { SectionTabs } from '@/ui/SectionTabs';
import styles from './RequestSections.module.css';

/** Các mục của request: Params, Xác thực, Headers, Body… do từng tính năng góp vào. */
export function RequestSections({ id }: { id: string }) {
  const sections = contributions('requestSections');
  const [wanted, choose] = useSection('request', id, 'params');
  const current = sections.find((section) => section.id === wanted) ?? sections[0];
  if (!current) return null;
  const { component: Current } = current;
  return (
    <div className={styles.sections}>
      <Tabs id={id} sections={sections} current={current.id} onChange={choose} />
      <div className={styles.content}>
        <Current key={current.id} id={id} />
      </div>
    </div>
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
      label={t('Các mục của request')}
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
    />
  );
}
