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
      title: t('Chọn file CA'),
      many: true,
      types: [CERTIFICATES],
    });
    changeSettings({ caFiles: [...new Set([...caFiles, ...picked])] });
  };
  return (
    <>
      <Group title={t('Chứng chỉ của bạn')}>
        <Block of="certificates" title="mTLS">
          <p>{t('Server nào đòi chứng chỉ thì app gửi chứng chỉ có địa chỉ khớp.')}</p>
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
              {t('Thêm chứng chỉ')}
            </Button>
          </div>
        </Block>
      </Group>
      <Group title={t('CA được tin thêm')}>
        <Block of="caFiles" title="CA">
          {caFiles.length > 0 && (
            <ul className={styles.list}>
              {caFiles.map((path) => (
                <li key={path} className={styles.item}>
                  <span className={`${styles.path} mono selectable`}>{path}</span>
                  <IconButton
                    label={t('Bỏ {name}', { name: path })}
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
              {t('Thêm file CA')}
            </Button>
          </div>
        </Block>
      </Group>
      <Group title={t('Gỡ lỗi TLS')}>
        <Block of="tlsKeyLog" title="SSLKEYLOGFILE Wireshark">
          <PathField
            label={t('Ghi khóa phiên TLS ra file')}
            hint={t('Để Wireshark giải mã được lưu lượng. Trống là không ghi.')}
            value={tlsKeyLog}
            toSave="tls-keys.log"
            onChange={(path) => changeSettings({ tlsKeyLog: path })}
          />
          {tlsKeyLog && (
            <p className={styles.warning}>
              {t('Ai có file này đều đọc được những gì bạn đã gửi. Xong việc thì xóa nó đi.')}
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
    <section className={styles.card} aria-label={host || t('Chứng chỉ mới')}>
      <div className={styles.head}>
        <Checkbox
          label={t('Dùng chứng chỉ này')}
          checked={enabled}
          onChange={(on) => onChange({ enabled: on })}
        />
        <span />
        <IconButton label={t('Xóa chứng chỉ')} icon={Trash2} size="sm" onClick={onRemove} />
      </div>
      <TextField
        label={t('Địa chỉ')}
        mono
        value={host}
        placeholder="https://*.example.com"
        hint={t('Để trống là dùng cho mọi server.')}
        onChange={(next) => onChange({ host: next })}
      />
      <PathField
        label={t('File chứng chỉ')}
        value={cert}
        types={[CERTIFICATES]}
        placeholder="client.pem"
        onChange={(path) => onChange({ cert: path })}
      />
      {!isPfx && (
        <PathField
          label={t('File khóa')}
          value={key}
          types={[KEYS]}
          placeholder="client.key"
          hint={t('Để trống nếu khóa nằm chung file với chứng chỉ.')}
          onChange={(path) => onChange({ key: path })}
        />
      )}
      <SecretSetting name={id} label={t('Mật khẩu của file, nếu có')} />
    </section>
  );
}
