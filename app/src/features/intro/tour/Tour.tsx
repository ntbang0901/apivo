import { Popover as Base } from '@base-ui/react/popover';
import { X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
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

/**
 * Viền quanh chỗ đang chỉ, đi theo từng khung hình vì người dùng có thể đang kéo thanh chia. Phải là một
 * lớp riêng: `outline` của chính chỗ đó bị những phần cuộn được ở trong che mất.
 */
function Ring({ target }: { target: HTMLElement }) {
  const ring = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    let frame = 0;
    let drawn = '';
    const follow = () => {
      const box = ring.current;
      if (box) {
        const { left, top, width, height } = target.getBoundingClientRect();
        // Trong trình duyệt thì cỡ giao diện là `zoom` của CSS, số đo ra đã nhân sẵn với nó.
        const scale = box.getBoundingClientRect().width / box.offsetWidth || 1;
        const [x, y, w, h] = [left, top, width, height].map((side) => `${side / scale}px`);
        const next = `left:${x};top:${y};width:${w};height:${h}`;
        if (next !== drawn) box.style.cssText = next;
        drawn = next;
      }
      frame = requestAnimationFrame(follow);
    };
    follow();
    return () => cancelAnimationFrame(frame);
  }, [target]);
  return createPortal(
    <div ref={ring} className={styles.ring} data-tour-ring aria-hidden />,
    document.body,
  );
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
      return;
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
      <Ring target={target} />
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
              <IconButton label={t('Close')} icon={X} size="sm" onClick={leave} />
            </div>
            <Base.Description className={styles.about}>{stop.about()}</Base.Description>
            {stop.id === 'palette' && search && <Kbd keys={search} />}
            <div className={styles.foot}>
              <span className={styles.count}>
                {at + 1}/{STOPS.length}
              </span>
              {at > 0 && (
                <Button size="sm" onClick={() => move(-1)}>
                  {t('Back')}
                </Button>
              )}
              <Button
                size="sm"
                variant="primary"
                ref={focusFirst}
                onClick={isLast ? leave : () => move(1)}
              >
                {isLast ? t('Done') : t('Next')}
              </Button>
            </div>
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
