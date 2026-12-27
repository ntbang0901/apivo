import { Dialog as Base } from '@base-ui/react/dialog';
import clsx from 'clsx';
import { ArrowLeft } from 'lucide-react';
import { Lockup } from '@/brand/Lockup';
import { Mark } from '@/brand/Mark';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { dismissing } from '@/ui/dismiss';
import styles from './Intro.module.css';
import { closeIntro, goTo, STEPS, useStep } from './state';
import { Hello } from './steps/Hello';
import { Origin } from './steps/Origin';
import { TryIt } from './steps/TryIt';

const PAGES = [
  { title: () => t('Chào mừng đến với {app}'), component: Hello },
  { title: () => t('Bạn đang dùng gì?'), component: Origin },
  { title: () => t('Gửi request đầu tiên'), component: TryIt },
];

const NUMBERS = Array.from({ length: STEPS }, (_, at) => at + 1);

/** Đưa con trỏ vào việc chính của bước vừa hiện. */
const focusMain = (page: HTMLElement | null) =>
  page?.querySelector<HTMLElement>('[data-first-focus]')?.focus();

export function Intro() {
  const step = useStep();
  const { title, component: Page } = PAGES[step - 1] ?? (PAGES[0] as (typeof PAGES)[number]);
  return (
    <Base.Root open onOpenChange={dismissing(closeIntro)} disablePointerDismissal>
      <Base.Portal>
        <Base.Popup data-dialog className={styles.screen} initialFocus={false}>
          <header
            className={styles.header}
            data-tauri-drag-region={platform.hasTrafficLights || undefined}
          >
            <Button variant="ghost" onClick={closeIntro}>
              {t('Bỏ qua§giới thiệu')}
            </Button>
          </header>
          <div key={step} ref={focusMain} className={styles.sheet}>
            <div className={styles.middle}>
              <div className={styles.page}>
                {step === 1 ? (
                  <Mark size={72} motion="once" />
                ) : (
                  <Lockup size={24} className={styles.lockup} />
                )}
                <Base.Title className={styles.title}>{title()}</Base.Title>
                <Page />
              </div>
            </div>
            <footer className={styles.footer}>
              <div className={styles.back}>
                {step > 1 && (
                  <Button variant="ghost" icon={ArrowLeft} onClick={() => goTo(step - 1)}>
                    {t('Lùi')}
                  </Button>
                )}
              </div>
              <div className={styles.where}>
                <span aria-hidden className={styles.dots}>
                  {NUMBERS.map((number) => (
                    <span key={number} className={clsx(number <= step && styles.done)} />
                  ))}
                </span>
                <span>{t('Bước {step}/{total}', { step, total: STEPS })}</span>
              </div>
              <div className={styles.next}>
                {step === 1 && (
                  <Button variant="primary" data-first-focus onClick={() => goTo(2)}>
                    {t('Tiếp')}
                  </Button>
                )}
              </div>
            </footer>
          </div>
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}
