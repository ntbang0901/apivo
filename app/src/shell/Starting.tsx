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

/** Opening faster than this many ms goes straight into the app. Matches `brand/boot.css`. */
export const QUICK = 250;
const FADE = 150;

/**
 * The window is created hidden. If the app is ready soon it appears ready; longer, it appears with the boot
 * screen. Calling `show` on a shown window does nothing.
 */
export function appearIfSlow(show: () => void): void {
  setTimeout(show, Math.max(0, QUICK - performance.now()));
}

/** The boot screen of `index.html`, while still there and not yet fading. */
const bootWords = () => document.querySelector('#boot:not([data-leaving]) #boot-words');

export function dismissBoot(): void {
  const boot = document.getElementById('boot');
  if (!boot || boot.dataset.leaving) return;
  // Fading something not yet shown looks like a flash.
  if (getComputedStyle(boot).visibility === 'hidden') {
    boot.remove();
    return;
  }
  boot.dataset.leaving = 'true';
  setTimeout(() => boot.remove(), FADE);
}

/** Reading the workspace. The first time, writes into the boot screen already on the page. */
export function Starting() {
  const [boot] = useState(bootWords);
  // The first screen times from when the page started loading, later ones from when they appeared.
  const [since] = useState(() => (boot ? 0 : performance.now()));
  const isSlow = useSlow(true);
  useNaming(boot);
  if (boot) return createPortal(<Progress since={since} />, boot);
  return (
    <main className={styles.page}>
      {/* Switching workspaces usually finishes at once; the mark only appears when the wait is noticeable. */}
      {isSlow && <Mark size={56} writing />}
      <Progress since={since} />
    </main>
  );
}

/**
 * When opening the app the name on the boot screen turns into the mark from the moment the screen appears. If
 * the app is ready earlier the animation is cut short; nobody waits for it.
 */
function useNaming(boot: Element | null): void {
  useEffect(() => {
    const stage = boot?.parentElement?.querySelector<SVGElement>('.naming');
    if (!stage) return;
    // If settings are read and the language differs from the machine's the whole app redraws, and the
    // animation must continue rather than restart.
    stage.dataset.starts ??= String(Math.max(QUICK, performance.now()) + HOLD);
    return playNaming(stage, Number(stage.dataset.starts) - performance.now());
  }, [boot]);
}

/** A long wait says what it is doing; a very long one offers a way out. */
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
