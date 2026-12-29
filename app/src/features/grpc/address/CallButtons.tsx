import { CheckCheck, SendHorizontal, Square } from 'lucide-react';
import { type CSSProperties, useEffect, useState } from 'react';
import { formatNumber, t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useEnvironment } from '@/state/environments';
import { useSends } from '@/state/send';
import { useActiveEnvironment } from '@/state/variables';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { cancelCall, startCall, useCalls } from '../calls';
import { finishSending, keepCaret, sayChosen } from '../sending';
import styles from './AddressBar.module.css';

/** Call, and while running also send more messages, end sending, cancel. */
export function CallButtons({ id }: { id: string }) {
  const running = useCalls((state) => state.running[id]);
  const keys = useShortcut('request.send');
  const stopKeys = useShortcut('request.cancel');
  const environment = useEnvironment(useActiveEnvironment());
  const real = environment?.careful ? environment : null;
  const careful = {
    'data-careful': real ? true : undefined,
    style: real?.color ? ({ '--careful': real.color } as CSSProperties) : undefined,
    title: real
      ? t('Using a production environment: {name}', { name: namedOr(real.name) })
      : undefined,
  };
  if (!running) {
    return (
      <div className={styles.buttons} {...careful}>
        <Button
          variant="primary"
          icon={SendHorizontal}
          shortcut={keys}
          onClick={() => void startCall(id)}
        >
          {t('Invoke')}
        </Button>
      </div>
    );
  }
  return (
    <div className={styles.buttons}>
      {running.canSend && (
        <>
          <span {...careful} className={styles.careful}>
            <Button
              variant="primary"
              icon={SendHorizontal}
              shortcut={keys}
              onMouseDown={keepCaret}
              onClick={() => void sayChosen(id)}
            >
              {t('Send message')}
            </Button>
          </span>
          <Button icon={CheckCheck} onClick={() => void finishSending(id)}>
            {t('Finish sending')}
          </Button>
        </>
      )}
      <Button icon={Square} shortcut={stopKeys} onClick={() => void cancelCall(id)}>
        {t('Cancel')}
        <Elapsed id={id} />
      </Button>
    </div>
  );
}

function Elapsed({ id }: { id: string }) {
  const startedAt = useSends((state) => state.sending[id]?.startedAt);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, []);
  if (startedAt === undefined) return null;
  return (
    <span className={styles.elapsed}>{formatNumber(Math.max(0, now - startedAt) / 1000, 1)} s</span>
  );
}
