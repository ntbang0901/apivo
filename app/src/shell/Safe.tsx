import { CircleAlert } from 'lucide-react';
import { type ReactNode, useEffect } from 'react';
import { t } from '@/i18n';
import { reloadWindow } from '@/state/leaving';
import { report, showLog } from '@/state/mishaps';
import { Button } from '@/ui/Button';
import { Guard } from '@/ui/Guard';
import { EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { dismissBoot } from './Starting';

interface SafeProps {
  /** This part's name in the log, for example `tab:item`. */
  place: string;
  /** What is open here. Changing to another draws from scratch. */
  of?: string;
  /** A small part like a status bar button just disappears when broken. */
  small?: boolean;
  children: ReactNode;
}

/** A part of the window. When it breaks only this spot shows a notice; the rest keeps working. */
export function Safe({ place, of = '', small = false, children }: SafeProps) {
  return (
    <Guard
      resetKey={`${place} ${of}`}
      onError={(error) => report(place, error)}
      fallback={(retry) => !small && <Broken retry={retry} />}
    >
      {children}
    </Guard>
  );
}

function Broken({ retry }: { retry: () => void }) {
  // Breaking on the very first render, `App` does not get to remove the boot screen, which would cover this
  // notice.
  useEffect(dismissBoot, []);
  return (
    <EmptyState
      icon={CircleAlert}
      title={t('This part ran into an error')}
      actions={
        <>
          <Button variant="primary" onClick={retry}>
            {t('Try again')}
          </Button>
          <Button onClick={() => void reloadWindow()}>{t('Reload window')}</Button>
          <Button onClick={showLog}>{t('Show log')}</Button>
        </>
      }
    >
      {t('Everything else still works, and unsaved text is kept as a draft.')}
    </EmptyState>
  );
}

export function tellBrokenDialog(error: unknown): void {
  report('dialog', error);
  toast(t('The dialog ran into an error'), {
    kind: 'error',
    description: t('It was closed. Details are in the app log.'),
    action: { label: t('Show log'), run: showLog },
  });
}
