import { t } from '@/i18n';
import { ContextMenu } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import { useSidebar } from './areas';
import { barMenu, useBar } from './bars';
import { useSwapped } from './layout';
import styles from './Rail.module.css';
import { contributions } from './registry';

export function Rail() {
  const [current, choose] = useSidebar();
  const side = useSwapped() ? 'left' : 'right';
  const views = useBar('rail', contributions('sidebar'));
  return (
    <ContextMenu items={(target) => barMenu('rail', target)}>
      <nav className={styles.rail} data-region="rail" aria-label={t('Các mục chính')}>
        {views.map(({ id, title, icon: Icon }) => (
          <Tooltip key={id} content={title()} side={side}>
            <button
              type="button"
              data-bar-item={id}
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
    </ContextMenu>
  );
}
