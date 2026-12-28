import { PanelRight } from 'lucide-react';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { ContextMenu, Menu } from '@/ui/Menu';
import { useSidePanel } from './areas';
import { barMenu, useBar } from './bars';
import { useSwapped } from './layout';
import { contributions } from './registry';
import styles from './SidePanelIcons.module.css';

/**
 * Hàng biểu tượng chọn khung bên phải, chỉ hiện những khung dùng được với tab đang mở. Khung mở thì
 * hàng này là đầu khung, khung đóng thì nó nằm cuối hàng tab.
 */
export function SidePanelIcons({ inPanel = false }: { inPanel?: boolean }) {
  const [current, choose] = useSidePanel();
  const active = useTabs((state) => state.active);
  const swapped = useSwapped();
  const panels = useBar('panels', contributions('sidePanels')).filter((panel) =>
    panel.accepts(active),
  );
  if (!contributions('sidePanels').some((panel) => panel.accepts(active))) return null;
  const toggle = (id: string) => choose(current === id ? null : id);
  return (
    <ContextMenu items={(target) => barMenu('panels', target)}>
      <nav
        className={inPanel ? styles.head : styles.closed}
        data-swapped={swapped || undefined}
        data-region="panels"
        aria-label={t('More information')}
      >
        <div className={styles.row}>
          {panels.map(({ id, title, icon }) => (
            <span key={id} className={styles.slot} data-bar-item={id}>
              <IconButton
                label={title()}
                icon={icon}
                size="sm"
                className={styles.item}
                active={current === id}
                onClick={() => toggle(id)}
              />
            </span>
          ))}
        </div>
        {!inPanel && (
          <Menu
            align="end"
            items={panels.map(({ id, title, icon }) => ({
              label: title(),
              icon,
              onSelect: () => toggle(id),
            }))}
          >
            <IconButton
              label={t('More information')}
              icon={PanelRight}
              size="sm"
              className={styles.gathered}
            />
          </Menu>
        )}
      </nav>
    </ContextMenu>
  );
}
