import { useLayoutEffect, useRef } from 'react';
import styles from './ItemTab.module.css';

interface Props {
  tail: string;
  /** Tên đầy đủ, cho trình đọc màn hình. */
  full: string;
}

/** Tên lấy từ cuối địa chỉ. Không vừa thì mờ ở đầu, vì phần cuối mới khác nhau giữa các tab. */
export function TailName({ tail, full }: Props) {
  const box = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    const words = element?.firstElementChild as HTMLElement | null;
    if (!element || !words) return;
    const observer = new ResizeObserver(() =>
      element.toggleAttribute('data-cut', words.offsetWidth > element.clientWidth),
    );
    observer.observe(element);
    observer.observe(words);
    return () => observer.disconnect();
  }, []);
  const isSame = tail === full;
  return (
    <>
      <span ref={box} className={styles.tail} data-tail aria-hidden={!isSame || undefined}>
        <bdi>{tail}</bdi>
      </span>
      {!isSame && <span className="sr-only">{full}</span>}
    </>
  );
}
