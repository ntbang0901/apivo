import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { Select } from '@/ui/Select';
import { NumberField, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './Sections.module.css';

/** The largest number the engine reads for these two fields. */
const MOST = 4_294_967_295;

/** TLS, deadline and message size of a gRPC call. */
export function SettingsSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  if (!doc) return null;
  const { options, settings } = doc;
  const change = (some: Partial<typeof options>) =>
    editDoc<'grpc'>(id, { options: { ...options, ...some } });
  return (
    <div className={styles.page}>
      <div className={styles.row}>
        <Words
          name={t("Verify the server's certificate")}
          about={t('Only applies to calls over TLS.')}
        />
        <Select<boolean | null>
          label={t("Verify the server's certificate")}
          value={settings.verifyTls}
          options={[
            { value: null, label: t('Inherit') },
            { value: true, label: t('On') },
            { value: false, label: t('Off') },
          ]}
          onChange={(verifyTls) => editDoc<'grpc'>(id, { settings: { ...settings, verifyTls } })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Server name in the certificate')}
          about={t(
            'Fill in when the certificate is issued for a name other than the host in the URL.',
          )}
        />
        <TextField
          label={t('Server name in the certificate')}
          showLabel={false}
          value={options.serverName}
          placeholder={t('By URL')}
          onChange={(serverName) => change({ serverName })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Deadline')}
          about={t(
            'The app closes the call when it expires. Leave empty to wait until the server closes it.',
          )}
        />
        <NumberField
          label={t('Deadline')}
          showLabel={false}
          unit="ms"
          max={MOST}
          value={options.deadlineMs}
          placeholder={t('No limit')}
          onChange={(deadlineMs) => change({ deadlineMs: deadlineMs || null })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Largest received message')}
          about={t('A larger message stops the call. 0 means no limit.')}
        />
        <NumberField
          label={t('Largest received message')}
          showLabel={false}
          unit="MB"
          max={MOST}
          value={options.maxMessageMb}
          placeholder="64"
          onChange={(maxMessageMb) => change({ maxMessageMb })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Show fields with default values')}
          about={t('Fields the server did not send still show as 0, empty string, false.')}
        />
        <Checkbox
          label={t('Show fields with default values')}
          hideLabel
          checked={options.showDefaults}
          onChange={(showDefaults) => change({ showDefaults })}
        />
      </div>
    </div>
  );
}

function Words({ name, about }: { name: string; about: string }) {
  return (
    <div className={styles.words}>
      <span>{name}</span>
      <span className={styles.hint}>{about}</span>
    </div>
  );
}
