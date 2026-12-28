import type { SnippetNote } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { explain } from './notes';
import styles from './SnippetView.module.css';

interface Props {
  notes: SnippetNote[];
  secrets: boolean;
  onSecrets: (secrets: boolean) => void;
}

/** Những điều cần biết trước khi mang đoạn code đi. */
export function NoteBanners({ notes, secrets, onSecrets }: Props) {
  const { wrong, hidden, others } = explain(notes);
  return (
    <div className={styles.notes}>
      {secrets && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => onSecrets(false)}>
              {t('Hide them')}
            </Button>
          }
        >
          {t('This code contains secret values. Anyone who has it can use your keys.')}
        </Banner>
      )}
      {wrong.length > 0 && (
        <Banner kind="error">
          <Lines lines={wrong} />
        </Banner>
      )}
      {hidden.length > 0 && (
        <Banner
          actions={
            <Button size="sm" onClick={() => onSecrets(true)}>
              {t('Include secret values')}
            </Button>
          }
        >
          <Lines lines={hidden} />
        </Banner>
      )}
      {others.length > 0 && (
        <Banner>
          <Lines lines={others} />
        </Banner>
      )}
    </div>
  );
}

const Lines = ({ lines }: { lines: string[] }) => lines.map((line) => <p key={line}>{line}</p>);
