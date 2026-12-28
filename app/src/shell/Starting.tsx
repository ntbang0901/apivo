import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { Mark } from '@/brand/Mark';
import { HOLD, playNaming } from '@/brand/naming';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { abandonOpening, useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { useSlow } from '@/ui/delay';
import { openingText, useLingering } from './Opening';
import styles from './Starting.module.css';

/** Mở nhanh hơn chừng này ms thì vào thẳng app. Khớp với `brand/boot.css`. */
export const QUICK = 250;
const FADE = 150;

/**
 * Cửa sổ được tạo ở dạng ẩn. App mở xong sớm thì nó hiện ra đã sẵn sàng; lâu hơn thì hiện luôn cùng
 * màn khởi động. Gọi `show` cho một cửa sổ đã hiện không làm gì.
 */
export function appearIfSlow(show: () => void): void {
  setTimeout(show, Math.max(0, QUICK - performance.now()));
}

/** Màn khởi động của `index.html`, khi nó còn đó và chưa bắt đầu mờ đi. */
const bootWords = () => document.querySelector('#boot:not([data-leaving]) #boot-words');

export function dismissBoot(): void {
  const boot = document.getElementById('boot');
  if (!boot || boot.dataset.leaving) return;
  // Mờ dần một thứ chưa kịp hiện thì thành ra nháy.
  if (getComputedStyle(boot).visibility === 'hidden') {
    boot.remove();
    return;
  }
  boot.dataset.leaving = 'true';
  setTimeout(() => boot.remove(), FADE);
}

/** Đang đọc workspace. Lần đầu thì viết vào màn khởi động đã có sẵn trên trang. */
export function Starting() {
  const [boot] = useState(bootWords);
  // Màn đầu tiên tính giờ từ lúc trang bắt đầu nạp, các lần sau từ lúc nó hiện ra.
  const [since] = useState(() => (boot ? 0 : performance.now()));
  const isSlow = useSlow(true);
  useNaming(boot);
  if (boot) return createPortal(<Progress since={since} />, boot);
  return (
    <main className={styles.page}>
      {/* Đổi workspace thường xong ngay, dấu chỉ hiện khi việc đó đáng kể là đang chờ. */}
      {isSlow && <Mark size={56} writing />}
      <Progress since={since} />
    </main>
  );
}

/**
 * Lúc mở app, tên ở màn khởi động biến thành dấu kể từ khi màn đó hiện ra. App sẵn sàng sớm hơn thì
 * chuyển động bị bỏ ngang, không ai phải chờ nó.
 */
function useNaming(boot: Element | null): void {
  useEffect(() => {
    const stage = boot?.parentElement?.querySelector<SVGElement>('.naming');
    if (!stage) return;
    // Đọc được cài đặt mà khác tiếng của máy thì cả app vẽ lại, chuyển động phải đi tiếp chứ không về đầu.
    stage.dataset.starts ??= String(Math.max(QUICK, performance.now()) + HOLD);
    return playNaming(stage, Number(stage.dataset.starts) - performance.now());
  }, [boot]);
}

/** Đợi lâu thì nói đang làm gì, lâu quá thì đưa lối ra. */
function Progress({ since }: { since: number }) {
  const name = useSession((state) => state.opening);
  const wait = useLingering(since);
  return (
    <div className={styles.words}>
      <p role="status">{wait !== 'brief' && (name ? openingText(name) : t('Starting…'))}</p>
      {wait === 'stuck' && <Stuck canAbandon={name !== null} />}
    </div>
  );
}

function Stuck({ canAbandon }: { canAbandon: boolean }) {
  return (
    <>
      <p className={styles.note} role="status">
        {canAbandon
          ? t(
              'This is taking longer than usual. The folder may be on a network drive or a sleeping disk.',
            )
          : t('This is taking longer than usual. The app engine has not answered yet.')}
      </p>
      {canAbandon ? (
        <Button onClick={abandonOpening}>{t('Open another workspace')}</Button>
      ) : (
        <Button onClick={() => platform.reload()}>{t('Reload')}</Button>
      )}
    </>
  );
}
