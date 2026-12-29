import { t } from '@/i18n';
import type { TabData } from '@/state/tabs';
import { SearchField } from '@/ui/TextField';
import { findVariables, useFind } from './find';
import styles from './VariablesPanel.module.css';

/** The search box beside the panel title. */
export function VariablesFind({ tab: { id } }: { tab: TabData }) {
  const query = useFind((state) => state.queries[id] ?? '');
  return (
    <div className={styles.find}>
      <SearchField
        label={t('Find a variable')}
        value={query}
        onChange={(next) => findVariables(id, next)}
      />
    </div>
  );
}
