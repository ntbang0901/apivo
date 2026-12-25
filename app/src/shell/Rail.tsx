import { t } from '@/i18n';
import { Tooltip } from '@/ui/Tooltip';
import { useSidebar } from './areas';
import styles from './Rail.module.css';
import { contributions } from './registry';

export function Rail() {
  const [current, choose] = useSidebar();
  return (
    <nav className={styles.rail} aria-label={t('Các mục chính')}>
      {contributions('sidebar').map(({ id, title, icon: Icon }) => (
        <Tooltip key={id} content={title()} side="right">
          <button
            type="button"
            aria-label={title()}
            aria-pressed={current === id}
            className={styles.item}
            onClick={() => choose(current === id ? null : id)}
          >
            <Icon size={19} strokeWidth={1.75} aria-hidden />
          </button>
        </Tooltip>
      ))}
    </nav>
  );
}
