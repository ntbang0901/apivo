/**
 * While idle the user is not there, so things that can be fetched again are dropped without anyone noticing a
 * stall. Things that live only in memory are not touched.
 */
import { create } from 'zustand';

export const useSlack = create(() => ({ idle: false }));

const releases = new Set<() => void>();

export const onSlack = (release: () => void): void => {
  releases.add(release);
};

/** No typing, clicking or scrolling. */
const UNTOUCHED = 3 * 60_000;
/** The user is in another app. */
const BLURRED = 60_000;
/** The window is minimized or fully covered. */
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
  // Not in the capture phase: every field that loses focus reports `blur`, and only the whole window matters
  // here.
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
