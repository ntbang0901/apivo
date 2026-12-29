import { ArrowLeft, ArrowRight } from 'lucide-react';
import { t } from '@/i18n';
import { stepVisit, useCanStep } from '@/state/visits';
import { IconButton } from '@/ui/Button';
import { useShortcut } from './shortcuts';
import styles from './VisitButtons.module.css';

/** Go back and forward between viewed tabs. */
export function VisitButtons() {
  return (
    <div className={styles.visits}>
      <IconButton
        label={t('Go back to the previous tab')}
        icon={ArrowLeft}
        size="sm"
        disabled={!useCanStep(-1)}
        shortcut={useShortcut('tab.back')}
        onClick={() => stepVisit(-1)}
      />
      <IconButton
        label={t('Go forward again')}
        icon={ArrowRight}
        size="sm"
        disabled={!useCanStep(1)}
        shortcut={useShortcut('tab.forward')}
        onClick={() => stepVisit(1)}
      />
    </div>
  );
}
