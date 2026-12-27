import { Popover as Base } from '@base-ui/react/popover';
import { X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { t } from '@/i18n';
import { focusEditor } from '@/shell/regions';
import { useShortcut } from '@/shell/shortcuts';
import { Button, IconButton } from '@/ui/Button';
import { Kbd } from '@/ui/Kbd';
import { endTour, move, useTour } from './state';
import { STOPS, type Stop } from './stops';
import styles from './Tour.module.css';

/** Vừa mở một vùng ra thì đợi chừng này ms cho nó vẽ xong rồi mới kết luận là không có. */
const DRAWING = 500;

export function Tour() {
  const at = useTour((state) => state.at);
  const stop = at === null ? undefined : STOPS[at];
  if (at === null || !stop) return null;
  return <Card key={stop.id} stop={stop} at={at} />;
}

/** Chỗ đang chỉ, tìm lại mỗi khi trang đổi: chuyển tab, đóng khung, đổi cỡ cửa sổ. */
function useTarget(find: Stop['find']): HTMLElement | null {
  const [target, setTarget] = useState<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const look = () => setTarget(find());
    look();
    const observer = new MutationObserver(look);
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['style', 'class', 'hidden'],
    });
    window.addEventListener('resize', look);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', look);
    };
  }, [find]);
  return target;
}

const focusFirst = (button: HTMLButtonElement | null) => button?.focus();

function Card({ stop, at }: { stop: Stop; at: number }) {
  const target = useTarget(stop.find);
  const seen = useRef(false);
  const search = useShortcut('app.search');
  useEffect(() => stop.prepare?.(), [stop]);
  useEffect(() => {
    if (target) {
      seen.current = true;
      target.dataset.tourLit = '';
      return () => void delete target.dataset.tourLit;
    }
    // Chưa từng có thì sang điểm sau; đang chỉ mà người dùng đóng mất thì thôi dạo.
    const timer = setTimeout(
      () => (seen.current ? endTour() : move(useTour.getState().step)),
      DRAWING,
    );
    return () => clearTimeout(timer);
  }, [target]);
  if (!target) return null;
  const leave = () => {
    endTour();
    focusEditor();
  };
  const isLast = at === STOPS.length - 1;
  return (
    <Base.Root
      open
      // Bấm ra ngoài là đang thử chính thứ được chỉ, nên chỉ Escape mới đóng.
      onOpenChange={(open, { reason }) => !open && reason === 'escape-key' && leave()}
    >
      <Base.Portal>
        <Base.Positioner
          anchor={target}
          side={stop.side}
          sideOffset={10}
          className={styles.positioner}
        >
          <Base.Popup className={styles.card} initialFocus={false} finalFocus={false}>
            <div className={styles.head}>
              <Base.Title className={styles.title}>{stop.title()}</Base.Title>
              <IconButton label={t('Đóng')} icon={X} size="sm" onClick={leave} />
            </div>
            <Base.Description className={styles.about}>{stop.about()}</Base.Description>
            {stop.id === 'palette' && search && <Kbd keys={search} />}
            <div className={styles.foot}>
              <span className={styles.count}>
                {at + 1}/{STOPS.length}
              </span>
              {at > 0 && (
                <Button size="sm" onClick={() => move(-1)}>
                  {t('Lùi')}
                </Button>
              )}
              <Button
                size="sm"
                variant="primary"
                ref={focusFirst}
                onClick={isLast ? leave : () => move(1)}
              >
                {isLast ? t('Xong') : t('Tiếp')}
              </Button>
            </div>
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
