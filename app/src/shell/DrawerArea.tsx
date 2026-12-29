import { X } from 'lucide-react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { SectionTabs } from '@/ui/SectionTabs';
import styles from './Areas.module.css';
import { useDrawer } from './areas';
import { contributions } from './registry';
import { Safe } from './Safe';

function useShownDrawers() {
  // The list is fixed once features are registered, so the hooks run in the same order every time.
  return contributions('drawers').filter(({ useShown }) => useShown?.() ?? true);
}

export function DrawerArea() {
  const [current, choose] = useDrawer();
  const drawers = useShownDrawers();
  const drawer = drawers.find(({ id }) => id === current) ?? drawers[0];
  if (!drawer) return null;
  const View = drawer.component;
  return (
    <section className={styles.area} aria-label={drawer.title()}>
      <SectionTabs
        label={t('Bottom panel')}
        value={drawer.id}
        sections={drawers.map(({ id, title }) => ({ id, label: title() }))}
        onChange={choose}
        trailing={
          <IconButton
            label={t('Close bottom panel')}
            icon={X}
            size="sm"
            onClick={() => choose(null)}
          />
        }
      />
      <Safe place={`drawer:${drawer.id}`}>
        <View />
      </Safe>
    </section>
  );
}
