import { Box, type LucideIcon } from 'lucide-react';
import { type DragEvent, useRef } from 'react';
import { t } from '@/i18n';
import { ContextMenu } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import { setArea, showArea, useSidebar } from './areas';
import { barMenu, sidebarViews, useBar } from './bars';
import { isSection } from './openSections';
import styles from './Rail.module.css';

/** Holding something dragged over an icon this long opens that section, to drop inside. */
export const OPEN_DELAY = 500;

/** Remembers the last opened collapsible section, so pressing the Items tab returns there. */
let lastSection = 'collections';

export function Rail() {
  const [current, choose] = useSidebar();
  const views = useBar('rail', sidebarViews());
  const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);
  if (current && isSection(current)) lastSection = current;
  const openLater = (event: DragEvent, run: () => void) => {
    if (!event.dataTransfer.types.some((type) => type.includes('x-s1post'))) return;
    waiting.current = setTimeout(run, OPEN_DELAY);
  };
  const stop = () => clearTimeout(waiting.current);
  const item = (title: string, Icon: LucideIcon, isOn: boolean, press: () => void, id?: string) => (
    <Tooltip key={id ?? 'items'} content={title}>
      <button
        type="button"
        data-bar-item={id}
        aria-label={title}
        aria-pressed={isOn}
        className={styles.item}
        onClick={press}
        onDragEnter={(event) => !isOn && openLater(event, press)}
        onDragLeave={stop}
        onDrop={stop}
      >
        <Icon size={16} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      </button>
    </Tooltip>
  );
  const onItems = current !== null && isSection(current);
  return (
    <ContextMenu items={(target) => barMenu('rail', target)}>
      <nav className={styles.rail} data-region="rail" aria-label={t('Main sections')}>
        {item(t('Items'), Box, onItems, () =>
          onItems ? choose(null) : setArea('sidebar', lastSection),
        )}
        {views
          .filter(({ place }) => place === 'tab')
          .map(({ id, title, icon }) =>
            item(
              title(),
              icon,
              current === id,
              () => (current === id ? choose(null) : showArea('sidebar', id)),
              id,
            ),
          )}
      </nav>
    </ContextMenu>
  );
}
