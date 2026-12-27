import { ChartColumn, FileText } from 'lucide-react';
import type { ReactNode } from 'react';
import { type EditorSection, sectionsFor } from '@/shell/registry';
import { showSection } from '@/state/sections';
import { requestOf } from '@/state/send';
import { useSectionStates } from '../../parts/sections';
import styles from './BodyBar.module.css';
import { Toggle } from './Toggle';

/**
 * Nút sang những phần xem khác nằm dưới mục body, ví dụ trang do script dựng. Kết quả chạy collection
 * bày các phần đó thành mục riêng nên không cần nút.
 */
export function useViewToggles(id: string): ReactNode[] {
  const views = sectionsFor('responseSections', 'request').filter(({ under }) => under === 'body');
  const states = useSectionStates(id, views);
  if (requestOf(id) !== id) return [];
  return views.flatMap((section, index) =>
    states[index]?.isShown ? (
      <Toggle
        key={section.id}
        icon={ChartColumn}
        pressed={false}
        isView
        onClick={() => showSection('response', id, section.id)}
      >
        {section.title()}
      </Toggle>
    ) : (
      []
    ),
  );
}

interface Props {
  parent: EditorSection;
  current: EditorSection;
  onChange: (section: string) => void;
}

/** Hàng hai khi đang xem một phần nằm dưới body, để về lại được. */
export function ViewBar({ parent, current, onChange }: Props) {
  return (
    <div className={styles.bar} data-response-row="view">
      <Toggle icon={FileText} pressed={false} onClick={() => onChange(parent.id)}>
        {parent.title()}
      </Toggle>
      <Toggle icon={ChartColumn} pressed isView onClick={() => onChange(parent.id)}>
        {current.title()}
      </Toggle>
    </div>
  );
}
