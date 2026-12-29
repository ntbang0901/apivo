import type { Sharing } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import styles from './sync.module.css';

export const accessLabel = (access: Sharing) =>
  ({ teamEdit: t('Team can edit'), teamView: t('Team can view'), private: t('Private') })[access];

const meaning = (access: Sharing) =>
  ({
    teamEdit: t('Everyone with an account on the server can open and change it.'),
    teamView: t('Everyone with an account on the server can open it, not change it.'),
    private: t('Only its creator and those who manage the server can open it.'),
  })[access];

interface Props {
  value: Sharing;
  disabled?: boolean;
  onChange: (access: Sharing) => void;
}

/** Who on the server can open a workspace. */
export function AccessField({ value, disabled = false, onChange }: Props) {
  const label = t('Who can open it');
  return (
    <div className={styles.access}>
      <span className={styles.heading}>{label}</span>
      <Select<Sharing>
        label={label}
        value={value}
        disabled={disabled}
        options={(['teamEdit', 'teamView', 'private'] as const).map((one) => ({
          value: one,
          label: accessLabel(one),
          description: meaning(one),
        }))}
        onChange={onChange}
      />
      <span className={styles.dim}>{meaning(value)}</span>
    </div>
  );
}
