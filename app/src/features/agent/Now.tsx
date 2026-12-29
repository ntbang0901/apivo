import { CircleStop, Settings } from 'lucide-react';
import { type ReactNode, useLayoutEffect, useRef } from 'react';
import { t } from '@/i18n';
import { openSettings } from '@/state/settingsPage';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import styles from './agent.module.css';
import { doing } from './words';
import { stopAgents, useWorking } from './working';

/**
 * The button becomes another one when it gains or loses its menu or its reason to be off. The keyboard
 * has to stay on it, and a removed element sends no blur, so `isHeld` still tells that it was there.
 */
function Held({ version, children }: { version: number; children: ReactNode }) {
  const box = useRef<HTMLSpanElement>(null);
  const isHeld = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the button was replaced
  useLayoutEffect(() => {
    if (isHeld.current) box.current?.querySelector('button')?.focus({ preventScroll: true });
  }, [version]);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only follows where the keyboard is
    <span
      ref={box}
      onFocus={() => {
        isHeld.current = true;
      }}
      onBlur={() => {
        isHeld.current = false;
      }}
    >
      {children}
    </span>
  );
}

/**
 * The bar above the list. It is always there with its buttons in place, so an agent starting and
 * stopping moves nothing.
 */
export function Now() {
  const working = useWorking();
  const [one, other] = working;
  const idle = t('No agent is working');
  const words = !one
    ? idle
    : other
      ? t('{count} agents are working', { count: working.length })
      : doing(one);
  const stop = (
    <Button
      size="sm"
      icon={CircleStop}
      unavailable={one ? undefined : idle}
      onClick={other ? undefined : () => stopAgents(one?.session)}
    >
      {t('Stop')}
    </Button>
  );
  return (
    <div className={styles.now}>
      {one && <span className={styles.dot} data-waiting={one.waiting || undefined} aria-hidden />}
      <span role="status" className={styles.name} title={words} data-idle={one ? undefined : ''}>
        {words}
      </span>
      <Held version={Math.min(working.length, 2)}>
        {other ? (
          <Menu
            align="end"
            items={[
              ...working.map((each) => ({
                label: doing(each),
                icon: CircleStop,
                onSelect: () => stopAgents(each.session),
              })),
              '-',
              { label: t('Stop all agents'), icon: CircleStop, onSelect: () => stopAgents() },
            ]}
          >
            {stop}
          </Menu>
        ) : (
          stop
        )}
      </Held>
      <IconButton
        label={t('Agent settings')}
        icon={Settings}
        size="sm"
        onClick={() => openSettings('agents')}
      />
    </div>
  );
}
