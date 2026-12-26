import type { Needs } from '@/engine/api';
import { variableNames } from '@/features/parts/leftBehind';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import styles from './transfer.module.css';

interface Props {
  needs: Needs;
  /** ID của những môi trường sẽ được chép theo. */
  chosen: string[];
  onChange: (ids: string[]) => void;
}

/** Những môi trường nơi nhận chưa có mà thứ sắp chuyển cần tới. */
export const missingEnvironments = ({ environments }: Needs) =>
  environments.filter(({ exists }) => !exists);

/** Chọn mang theo môi trường nào, và nói trước giá trị nào sẽ phải nhập lại. */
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
          <legend>{t('Chép theo môi trường')}</legend>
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
                <span className={styles.uses}>
                  {t('có biến {names}', { names: uses.join(', ') })}
                </span>
              )}
            </div>
          ))}
        </fieldset>
      )}
      {needs.variables.length > 0 && (
        <p className={styles.note}>
          {t('Biến của collection không đi theo: {names}.', {
            names: variableNames(needs.variables),
          })}
        </p>
      )}
      {secrets.length > 0 && (
        <p className={styles.note}>
          {t('Giá trị bí mật ở lại máy này, sang đó phải nhập lại: {names}.', {
            names: variableNames(secrets),
          })}
        </p>
      )}
    </>
  );
}
