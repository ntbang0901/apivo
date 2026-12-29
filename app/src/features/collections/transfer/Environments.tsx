import type { Needs } from '@/engine/api';
import { variableNames } from '@/features/parts/leftBehind';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import styles from './transfer.module.css';

interface Props {
  needs: Needs;
  /** IDs of the environments copied along. */
  chosen: string[];
  onChange: (ids: string[]) => void;
}

/** Environments the destination lacks that the moved things need. */
export const missingEnvironments = ({ environments }: Needs) =>
  environments.filter(({ exists }) => !exists);

/** Chooses which environments to bring, and says up front which values will have to be entered again. */
export function Environments({ needs, chosen, onChange }: Props) {
  const missing = missingEnvironments(needs);
  const going = missing.filter(({ id }) => chosen.includes(id));
  const secrets = [
    ...needs.secrets,
    ...going.map(({ name, secrets }) => ({ name, variables: secrets })),
  ].filter(({ variables }) => variables.length);
  return (
    <>
      {missing.length > 0 && (
        <fieldset className={styles.environments}>
          <legend>{t('Copy environments too')}</legend>
          {missing.map(({ id, name, uses }) => (
            <div key={id} className={styles.environment}>
              <Checkbox
                label={name}
                checked={chosen.includes(id)}
                onChange={(isOn) =>
                  onChange(isOn ? [...chosen, id] : chosen.filter((one) => one !== id))
                }
              />
              {uses.length > 0 && (
                <span className={styles.uses}>{t('has {names}', { names: uses.join(', ') })}</span>
              )}
            </div>
          ))}
        </fieldset>
      )}
      {needs.variables.length > 0 && (
        <p className={styles.note}>
          {t("Collection variables don't come along: {names}.", {
            names: variableNames(needs.variables),
          })}
        </p>
      )}
      {secrets.length > 0 && (
        <p className={styles.note}>
          {t('Secret values are not copied and must be entered again there: {names}.', {
            names: variableNames(secrets),
          })}
        </p>
      )}
    </>
  );
}
