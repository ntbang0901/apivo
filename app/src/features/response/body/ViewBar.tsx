import { ChartColumn, FileText } from 'lucide-react';
import type { EditorSection } from '@/shell/registry';
import { Toggle } from './BodyBar';
import styles from './BodyBar.module.css';

interface Props {
  parent: EditorSection;
  current: EditorSection;
  onChange: (section: string) => void;
}

/** Hàng hai khi đang xem một phần nằm dưới body, để về lại được. */
export function ViewBar({ parent, current, onChange }: Props) {
  return (
    <div className={styles.bar}>
      <Toggle icon={FileText} pressed={false} onClick={() => onChange(parent.id)}>
        {parent.title()}
      </Toggle>
      <Toggle icon={ChartColumn} pressed onClick={() => onChange(parent.id)}>
        {current.title()}
      </Toggle>
    </div>
  );
}
