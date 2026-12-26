import { type DragEvent, useRef } from 'react';
import { t } from '@/i18n';
import { Tooltip } from '@/ui/Tooltip';
import { useSidebar } from './areas';
import styles from './Rail.module.css';
import { contributions } from './registry';

/** Giữ thứ đang kéo trên một biểu tượng chừng này thì mục đó mở ra, để thả được vào trong. */
const OPEN_DELAY = 500;

export function Rail() {
  const [current, choose] = useSidebar();
  const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);
  const openLater = (event: DragEvent, id: string) => {
    if (id === current || !event.dataTransfer.types.some((type) => type.includes('x-s1post'))) {
      return;
    }
    waiting.current = setTimeout(() => choose(id), OPEN_DELAY);
  };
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
            onDragEnter={(event) => openLater(event, id)}
            onDragLeave={() => clearTimeout(waiting.current)}
            onDrop={() => clearTimeout(waiting.current)}
          >
            <Icon size={19} strokeWidth={1.75} aria-hidden />
          </button>
        </Tooltip>
      ))}
    </nav>
  );
}
