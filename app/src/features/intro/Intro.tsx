import { Dialog as Base } from '@base-ui/react/dialog';
import clsx from 'clsx';
import { ArrowLeft } from 'lucide-react';
import { type FocusEvent, useEffect } from 'react';
import { Lockup } from '@/brand/Lockup';
import { NameToMark } from '@/brand/NameToMark';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { dismissing } from '@/ui/dismiss';
import styles from './Intro.module.css';
import { closeIntro, goTo, kept, STEPS, useStep } from './state';
import { Hello } from './steps/Hello';
import { Origin } from './steps/Origin';
import { TryIt } from './steps/TryIt';

const PAGES = [
  { title: () => t('Welcome to {app}'), component: Hello },
  { title: () => t('What do you use today?'), component: Origin },
  { title: () => t('Send your first request'), component: TryIt },
];

const NUMBERS = Array.from({ length: STEPS }, (_, at) => at + 1);

const GROUPS = '[role="radiogroup"]';

/** Focuses the main thing of the step just shown, or returns to the choice group in progress. */
function focusMain(page: HTMLElement | null): void {
  const group = page?.querySelectorAll(GROUPS)[kept.choosing];
  const chosen = group?.querySelector<HTMLElement>('[aria-checked="true"]');
  (chosen ?? page?.querySelector<HTMLElement>('[data-first-focus]'))?.focus();
}

/**
 * Skipping lets you type into the welcome screen's try-it field at once. Without a welcome screen, focus
 * returns where it was.
 */
const welcomeField = () => document.querySelector<HTMLElement>('main [data-first-focus]') ?? true;

function keepPlace({ currentTarget, target }: FocusEvent<HTMLElement>): void {
  const groups = [...currentTarget.querySelectorAll(GROUPS)];
  kept.choosing = groups.findIndex((group) => group.contains(target));
}

/** The mark on the first step. The name turns into the mark once; later redraws stand still. */
function Greeting() {
  useEffect(() => {
    kept.greeted = true;
  }, []);
  return <NameToMark settled={kept.greeted} />;
}

export function Intro() {
  const step = useStep();
  const { title, component: Page } = PAGES[step - 1] ?? (PAGES[0] as (typeof PAGES)[number]);
  return (
    <Base.Root open onOpenChange={dismissing(closeIntro)} disablePointerDismissal>
      <Base.Portal>
        <Base.Popup
          data-dialog
          className={styles.screen}
          initialFocus={false}
          finalFocus={welcomeField}
          onFocus={keepPlace}
        >
          <header
            className={styles.header}
            data-tauri-drag-region={platform.hasTrafficLights || undefined}
          >
            <Button variant="ghost" onClick={closeIntro}>
              {t('Skip')}
            </Button>
          </header>
          <div key={step} ref={focusMain} className={styles.sheet}>
            <div className={styles.middle}>
              <div className={styles.page}>
                {step === 1 ? <Greeting /> : <Lockup size={24} className={styles.lockup} />}
                <Base.Title className={styles.title}>{title()}</Base.Title>
                <Page />
              </div>
            </div>
            <footer className={styles.footer}>
              <div>
                {step > 1 && (
                  <Button variant="ghost" icon={ArrowLeft} onClick={() => goTo(step - 1)}>
                    {t('Back')}
                  </Button>
                )}
              </div>
              <div className={styles.where}>
                <span aria-hidden className={styles.dots}>
                  {NUMBERS.map((number) => (
                    <span key={number} className={clsx(number <= step && styles.done)} />
                  ))}
                </span>
                <span>{t('Step {step} of {total}', { step, total: STEPS })}</span>
              </div>
              <div className={styles.next}>
                {step === 1 && (
                  <Button variant="primary" data-first-focus onClick={() => goTo(2)}>
                    {t('Next')}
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
