import { X } from 'lucide-react';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import styles from './Areas.module.css';
import { useSidePanel } from './areas';
import { barMenu, useBar } from './bars';
import { contributions } from './registry';
import { Safe } from './Safe';

export function SidePanelArea() {
  const [current, choose] = useSidePanel();
  const active = useTabs((state) => state.active);
  const panel = contributions('sidePanels').find(({ id }) => id === current);
  if (!panel || !active) return null;
  const View = panel.component;
  const opened = `${active.type}:${active.id}`;
  return (
    <aside className={styles.area} aria-label={panel.title()}>
      <header className={styles.header}>
        <h2 className={styles.title}>{panel.title()}</h2>
        <IconButton label={t('Đóng khung phải')} icon={X} size="sm" onClick={() => choose(null)} />
      </header>
      <div className={styles.content}>
        <Safe place={`panel:${panel.id}`} of={opened}>
          <View key={opened} tab={active} />
        </Safe>
      </div>
    </aside>
  );
}

/**
 * Hàng biểu tượng bên phải, chỉ hiện những khung dùng được với tab đang mở. Không có khung nào thì
 * hàng vẫn giữ chỗ, để bề ngang của phần soạn thảo không nhảy khi đổi tab.
 */
export function SidePanelRail() {
  const [current, choose] = useSidePanel();
  const active = useTabs((state) => state.active);
  const panels = useBar('panels', contributions('sidePanels')).filter((panel) =>
    panel.accepts(active),
  );
  return (
    <ContextMenu items={(target) => barMenu('panels', target)}>
      <nav className={styles.rail} data-region="panels" aria-label={t('Thông tin thêm')}>
        {panels.map(({ id, title, icon }) => (
          <IconButton
            key={id}
            data-bar-item={id}
            label={title()}
            icon={icon}
            active={current === id}
            onClick={() => choose(current === id ? null : id)}
          />
        ))}
      </nav>
    </ContextMenu>
  );
}
