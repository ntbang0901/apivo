import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { Select } from '@/ui/Select';
import { NumberField, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './Sections.module.css';

/** Số lớn nhất phần ruột đọc được cho hai ô này. */
const MOST = 4_294_967_295;

/** TLS, hạn chờ và cỡ tin của một lời gọi gRPC. */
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
          name={t('Kiểm tra chứng chỉ của server')}
          about={t('Chỉ có tác dụng khi gọi qua TLS.')}
        />
        <Select<boolean | null>
          label={t('Kiểm tra chứng chỉ của server')}
          value={settings.verifyTls}
          options={[
            { value: null, label: t('Theo cấp trên') },
            { value: true, label: t('Bật') },
            { value: false, label: t('Tắt') },
          ]}
          onChange={(verifyTls) => editDoc<'grpc'>(id, { settings: { ...settings, verifyTls } })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Tên server trong chứng chỉ')}
          about={t('Điền khi chứng chỉ cấp cho tên khác với máy ghi ở địa chỉ.')}
        />
        <TextField
          label={t('Tên server trong chứng chỉ')}
          showLabel={false}
          value={options.serverName}
          placeholder={t('Theo địa chỉ')}
          onChange={(serverName) => change({ serverName })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Hạn chờ')}
          about={t('Quá hạn thì app đóng lời gọi. Để trống là chờ tới khi server đóng.')}
        />
        <NumberField
          label={t('Hạn chờ')}
          showLabel={false}
          unit="ms"
          max={MOST}
          value={options.deadlineMs}
          placeholder={t('Không giới hạn')}
          onChange={(deadlineMs) => change({ deadlineMs: deadlineMs || null })}
        />
      </div>
      <div className={styles.row}>
        <Words
          name={t('Tin nhận lớn nhất')}
          about={t('Tin lớn hơn thì app dừng lời gọi. 0 là không giới hạn.')}
        />
        <NumberField
          label={t('Tin nhận lớn nhất')}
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
          name={t('Hiện cả trường có giá trị mặc định')}
          about={t('Trường server không gửi vẫn hiện với số 0, chuỗi trống, false.')}
        />
        <Checkbox
          label={t('Hiện cả trường có giá trị mặc định')}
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
