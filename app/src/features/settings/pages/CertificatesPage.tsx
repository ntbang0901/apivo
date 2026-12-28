import { Plus, Trash2 } from 'lucide-react';
import type { ClientCertificate } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { changeSettings, useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { Block, Group } from '../Line';
import { PathField } from '../PathField';
import { SecretSetting } from '../SecretSetting';
import styles from './pages.module.css';

const CERTIFICATES = { name: 'Certificate', extensions: ['pem', 'crt', 'cer', 'pfx', 'p12'] };
const KEYS = { name: 'Key', extensions: ['pem', 'key'] };

export function CertificatesPage() {
  const { certificates, caFiles, tlsKeyLog } = useSettings();
  const change = (id: string, some: Partial<ClientCertificate>) =>
    changeSettings({
      certificates: certificates.map((one) => (one.id === id ? { ...one, ...some } : one)),
    });
  const add = () =>
    changeSettings({
      certificates: [
        ...certificates,
        { id: crypto.randomUUID(), host: '', cert: '', key: '', enabled: true },
      ],
    });
  const remove = (id: string) => {
    changeSettings({ certificates: certificates.filter((one) => one.id !== id) });
    void call('settings.setSecret', { name: id, value: null });
  };
  const addCa = async () => {
    const picked = await platform.pickFiles({
      title: t('Choose a CA file'),
      many: true,
      types: [CERTIFICATES],
    });
    changeSettings({ caFiles: [...new Set([...caFiles, ...picked])] });
  };
  return (
    <>
      <Group title={t('Your certificates')}>
        <Block of="certificates" title="mTLS">
          <p>
            {t(
              'When a server asks for a certificate, the app sends the one whose address matches.',
            )}
          </p>
          {certificates.map((certificate) => (
            <Certificate
              key={certificate.id}
              certificate={certificate}
              onChange={(some) => change(certificate.id, some)}
              onRemove={() => remove(certificate.id)}
            />
          ))}
          <div>
            <Button icon={Plus} onClick={add}>
              {t('Add certificate')}
            </Button>
          </div>
        </Block>
      </Group>
      <Group title={t('Extra trusted CAs')}>
        <Block of="caFiles" title="CA">
          {caFiles.length > 0 && (
            <ul className={styles.list}>
              {caFiles.map((path) => (
                <li key={path} className={styles.item}>
                  <span className={`${styles.path} mono selectable`}>{path}</span>
                  <IconButton
                    label={t('Remove {name}', { name: path })}
                    icon={Trash2}
                    size="sm"
                    onClick={() =>
                      changeSettings({ caFiles: caFiles.filter((other) => other !== path) })
                    }
                  />
                </li>
              ))}
            </ul>
          )}
          <div>
            <Button icon={Plus} onClick={() => void addCa()}>
              {t('Add CA file')}
            </Button>
          </div>
        </Block>
      </Group>
      <Group title={t('Debug TLS')}>
        <Block of="tlsKeyLog" title="SSLKEYLOGFILE Wireshark">
          <PathField
            label={t('Write TLS session keys to a file')}
            hint={t('Lets Wireshark decrypt the traffic. Leave empty to write nothing.')}
            value={tlsKeyLog}
            toSave="tls-keys.log"
            onChange={(path) => changeSettings({ tlsKeyLog: path })}
          />
          {tlsKeyLog && (
            <p className={styles.warning}>
              {t("Anyone with this file can read what you sent. Delete it when you're done.")}
            </p>
          )}
        </Block>
      </Group>
    </>
  );
}

interface Props {
  certificate: ClientCertificate;
  onChange: (some: Partial<ClientCertificate>) => void;
  onRemove: () => void;
}

function Certificate({ certificate, onChange, onRemove }: Props) {
  const { id, host, cert, key, enabled } = certificate;
  const isPfx = /\.(pfx|p12)$/i.test(cert);
  return (
    <section className={styles.card} aria-label={host || t('New certificate')}>
      <div className={styles.head}>
        <Checkbox
          label={t('Use this certificate')}
          checked={enabled}
          onChange={(on) => onChange({ enabled: on })}
        />
        <span />
        <IconButton label={t('Delete certificate')} icon={Trash2} size="sm" onClick={onRemove} />
      </div>
      <TextField
        label={t('URL')}
        mono
        value={host}
        placeholder="https://*.example.com"
        hint={t('Leave empty to use it for every server.')}
        onChange={(next) => onChange({ host: next })}
      />
      <PathField
        label={t('Certificate file')}
        value={cert}
        types={[CERTIFICATES]}
        placeholder="client.pem"
        onChange={(path) => onChange({ cert: path })}
      />
      {!isPfx && (
        <PathField
          label={t('Key file')}
          value={key}
          types={[KEYS]}
          placeholder="client.key"
          hint={t('Leave empty if the key is in the same file as the certificate.')}
          onChange={(path) => onChange({ key: path })}
        />
      )}
      <SecretSetting name={id} label={t('File password, if any')} />
    </section>
  );
}
