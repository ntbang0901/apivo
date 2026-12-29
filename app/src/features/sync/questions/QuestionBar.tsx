import { ChevronLeft, ChevronRight, CircleCheck, ExternalLink } from 'lucide-react';
import type { AnswerWith } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Segmented } from '@/ui/Toggle';
import styles from './questions.module.css';
import { DONE } from './words';

/** The choice just made, while the dialog stays open for other items. */
export interface Answered {
  id: string;
  name: string;
  take: AnswerWith;
  undo: string;
}

export type Look = 'spots' | 'yaml';

interface Props {
  /** Item number, counted from 1. */
  at: number;
  count: number;
  answered: Answered | null;
  look: Look;
  onGo: (by: number) => void;
  onUndo: () => void;
  onLook: (look: Look) => void;
  onOpen: (() => void) | null;
}

export function QuestionBar(props: Props) {
  const { at, count, answered, look, onGo, onUndo, onLook, onOpen } = props;
  return (
    <div className={styles.bar}>
      {count > 1 && (
        <div className={styles.steps}>
          <IconButton
            label={t('Previous conflict')}
            icon={ChevronLeft}
            size="sm"
            onClick={() => onGo(-1)}
          />
          <span role="status">{t('{at} of {count}', { at, count })}</span>
          <IconButton
            label={t('Next conflict')}
            icon={ChevronRight}
            size="sm"
            onClick={() => onGo(1)}
          />
        </div>
      )}
      <div className={styles.answered} role="status">
        {answered && (
          <>
            <CircleCheck size={14} aria-hidden />
            <span title={`${DONE[answered.take]()}: ${answered.name}`}>
              {DONE[answered.take]()}: {answered.name}
            </span>
            <Button size="sm" variant="ghost" onClick={onUndo}>
              {t('Undo')}
            </Button>
          </>
        )}
      </div>
      {onOpen && (
        <IconButton label={t('Open this item')} icon={ExternalLink} size="sm" onClick={onOpen} />
      )}
      <Segmented
        label={t('View§mode')}
        value={look}
        options={[
          { value: 'spots', label: t('Fields') },
          { value: 'yaml', label: 'YAML' },
        ]}
        onChange={onLook}
      />
    </div>
  );
}
