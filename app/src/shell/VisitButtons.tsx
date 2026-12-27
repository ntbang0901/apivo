import { ArrowLeft, ArrowRight } from 'lucide-react';
import { t } from '@/i18n';
import { stepVisit, useCanStep } from '@/state/visits';
import { IconButton } from '@/ui/Button';
import { useShortcut } from './shortcuts';
import styles from './VisitButtons.module.css';

/** Đi lui và đi tới giữa những tab đã xem. */
export function VisitButtons() {
  return (
    <div className={styles.visits}>
      <IconButton
        label={t('Lui về tab đã xem trước đó')}
        icon={ArrowLeft}
        size="sm"
        disabled={!useCanStep(-1)}
        shortcut={useShortcut('tab.back')}
        onClick={() => stepVisit(-1)}
      />
      <IconButton
        label={t('Tới tab vừa lui khỏi')}
        icon={ArrowRight}
        size="sm"
        disabled={!useCanStep(1)}
        shortcut={useShortcut('tab.forward')}
        onClick={() => stepVisit(1)}
      />
    </div>
  );
}
