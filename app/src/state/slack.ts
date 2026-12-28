/**
 * Lúc rảnh: người dùng không ở đó, nên bỏ được thứ lấy lại được mà không ai thấy khựng. Không đụng tới
 * thứ chỉ có trong bộ nhớ.
 */
import { create } from 'zustand';

export const useSlack = create(() => ({ idle: false }));

const releases = new Set<() => void>();

export const onSlack = (release: () => void): void => {
  releases.add(release);
};

/** Không gõ, bấm hay cuộn. */
const UNTOUCHED = 3 * 60_000;
/** Đang ở app khác. */
const BLURRED = 60_000;
/** Cửa sổ thu xuống hay bị che hẳn. */
const HIDDEN = 5_000;

export function watchSlack(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const restAfter = (wait: number) => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      useSlack.setState({ idle: true });
      for (const release of releases) release();
    }, wait);
  };
  const wake = () => {
    if (useSlack.getState().idle) useSlack.setState({ idle: false });
    restAfter(UNTOUCHED);
  };
  const leave = () => restAfter(BLURRED);
  const look = () => (document.visibilityState === 'hidden' ? restAfter(HIDDEN) : wake());
  const listening = new AbortController();
  const options = { signal: listening.signal, capture: true, passive: true };
  for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel']) {
    window.addEventListener(type, wake, options);
  }
  // Không bắt lúc đang xuống: ô nào mất con trỏ cũng báo `blur`, còn ở đây chỉ hỏi cả cửa sổ.
  window.addEventListener('focus', wake, { signal: listening.signal });
  window.addEventListener('blur', leave, { signal: listening.signal });
  document.addEventListener('visibilitychange', look, options);
  restAfter(UNTOUCHED);
  return () => {
    clearTimeout(timer);
    listening.abort();
    useSlack.setState({ idle: false });
  };
}
