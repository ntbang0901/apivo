import type { PresetHit } from '@/engine/api';
import { t } from '@/i18n';
import { openPresets } from '../parts/headerPresets/PresetDialog';
import { describePlace } from '../parts/openHit';
import styles from './Results.module.css';

const open = ({ preset }: PresetHit) =>
  void openPresets({ rows: [], variables: [], onInsert: () => {}, start: preset });

/**
 * Matching header presets. They are not in the tree so they stand apart, and replace all does not change
 * them.
 */
export function PresetResults({ found }: { found: PresetHit[] }) {
  if (!found.length) return null;
  return (
    <ul className={styles.presets} aria-label={t('Matching header presets')}>
      {found.map((one) => (
        <li key={one.preset.id}>
          <button type="button" onClick={() => open(one)}>
            <span className={styles.name}>
              {t('Header preset “{name}”', { name: one.preset.name })}
            </span>
            {one.hits.slice(0, 3).map((hit) => (
              <span key={hit.pointer + hit.from} className={styles.where}>
                {describePlace(hit)}: {hit.before}
                <mark>{hit.text}</mark>
                {hit.after}
              </span>
            ))}
          </button>
        </li>
      ))}
    </ul>
  );
}
