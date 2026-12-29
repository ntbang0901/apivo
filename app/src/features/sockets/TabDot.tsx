import { t } from '@/i18n';
import { useSockets } from './store';
import styles from './TabDot.module.css';

/** A dot beside the tab name while the tab holds a connection. */
export function TabDot({ id }: { id: string }) {
  const state = useSockets((all) => all.tabs[id]?.view.state);
  if (!state || state === 'closed') return null;
  const label = state === 'open' ? t('Connected') : t('Waiting to connect');
  return (
    <span className={styles.dot} data-state={state} role="img" aria-label={label} title={label} />
  );
}
