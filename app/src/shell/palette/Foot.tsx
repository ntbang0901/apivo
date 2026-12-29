import { t } from '@/i18n';
import { Kbd } from '@/ui/Kbd';
import type { Entry } from './entries';
import styles from './Foot.module.css';
import { PREFIXES, type Prefix } from './find';

interface FootProps {
  entry: Entry | undefined;
  prefix: Prefix | null;
  onPrefix: (prefix: Prefix) => void;
}

/** Reminds of the keys usable on the selected row, and the prefixes that narrow the search. */
export function Foot({ entry, prefix, onPrefix }: FootProps) {
  const names: Record<Prefix, string> = {
    '>': t('commands'),
    '@': t('switch environment'),
    '#': t('tags'),
    '/': t('API path'),
  };
  return (
    <div className={styles.foot}>
      {entry?.run && (
        <span>
          <Kbd keys="Enter" /> {entry.action}
        </span>
      )}
      {entry?.sends && (
        <span>
          <Kbd keys="Mod+Enter" /> {t('Open and send')}
        </span>
      )}
      {entry?.item && (
        <span>
          <Kbd keys="Alt+Enter" /> {t('Open beside')}
        </span>
      )}
      <span className={styles.prefixes}>
        {PREFIXES.map((one) => (
          <button
            key={one}
            type="button"
            aria-pressed={one === prefix}
            onClick={() => onPrefix(one)}
          >
            <kbd>{one}</kbd> {names[one]}
          </button>
        ))}
      </span>
    </div>
  );
}
