import { ChartColumn, FileText } from 'lucide-react';
import type { ReactNode } from 'react';
import { type EditorSection, sectionsFor } from '@/shell/registry';
import { showSection } from '@/state/sections';
import { requestOf } from '@/state/send';
import { useSectionStates } from '../../parts/sections';
import styles from './BodyBar.module.css';
import { Toggle } from './Toggle';

/**
 * A button to other views nested under the body, for example a script-built page. Collection run results show
 * those as their own sections, so no button is needed.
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

/** The second row while viewing a part nested under the body, to get back. */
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
