import { RotateCcw } from 'lucide-react';
import { useState } from 'react';
import type { VersionItem, VersionView } from '@/engine/api';
import { ActionMark } from '@/features/parts/changes/ActionMark';
import { describePart, LOOKS } from '@/features/parts/changes/describe';
import { ShowMore, useFirst } from '@/features/parts/ShowMore';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import styles from './changes.module.css';
import { VersionHead } from './VersionHead';

const PAGE = 50;
/** One commit or one import can touch thousands of items. */
const ITEMS = 20;

interface Props {
  versions: VersionView[];
  onOpen: (version: VersionView, item: VersionItem) => void;
  /** Takes the whole tree back to this point, for collections and folders. */
  onRestoreAll?: ((version: VersionView) => void) | undefined;
  /** The item being viewed, so its name is not repeated on every row. */
  current?: string | undefined;
}

export function VersionList({ versions, onOpen, onRestoreAll, current }: Props) {
  const [shown, setShown] = useState(PAGE);
  return (
    <>
      <ol className={styles.versions}>
        {versions.slice(0, shown).map((version) => (
          <li key={version.reference} className={styles.version}>
            <VersionHead version={version} />
            <Items version={version} current={current} onOpen={onOpen} />
            {onRestoreAll && (
              <Button
                variant="ghost"
                size="sm"
                icon={RotateCcw}
                onClick={() => onRestoreAll(version)}
              >
                {t('Restore everything to this point…')}
              </Button>
            )}
          </li>
        ))}
      </ol>
      {versions.length > shown && (
        <Button variant="ghost" size="sm" onClick={() => setShown(shown + PAGE)}>
          {t('Show {count} older {count:entry|entries}', { count: versions.length - shown })}
        </Button>
      )}
    </>
  );
}

function Items({
  version,
  current,
  onOpen,
}: Pick<Props, 'current' | 'onOpen'> & { version: VersionView }) {
  const { first, left, showMore } = useFirst(version.items, ITEMS);
  return (
    <>
      <ul className={styles.items}>
        {first.map((item) => {
          const isCurrent = item.item === current;
          // A dropped name with no parts to list still has to say what happened.
          const parts =
            item.parts.map(describePart).join(', ') ||
            (isCurrent ? LOOKS[item.action].label() : '');
          return (
            <li key={item.item}>
              <button
                type="button"
                className={styles.item}
                title={[item.name, parts].filter(Boolean).join('\n')}
                onClick={() => onOpen(version, item)}
              >
                <ActionMark action={item.action} />
                {!isCurrent && (
                  <span className={styles.name}>
                    <ItemName name={item.name} />
                  </span>
                )}
                <span className={styles.quiet}>{parts}</span>
              </button>
            </li>
          );
        })}
      </ul>
      <ShowMore left={left} onClick={showMore} />
    </>
  );
}
