import type { ProxyMode, ProxySettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Segmented, Switch } from '@/ui/Toggle';
import { Group, Line, SwitchLine } from '../Line';
import { SecretSetting } from '../SecretSetting';
import styles from './pages.module.css';

const kinds = () => [
  { value: 'http', label: 'HTTP' },
  { value: 'socks5h', label: t('SOCKS5, proxy tìm địa chỉ') },
  { value: 'socks5', label: 'SOCKS5' },
  { value: 'socks4a', label: t('SOCKS4a, proxy tìm địa chỉ') },
  { value: 'socks4', label: 'SOCKS4' },
];

const splitList = (text: string) => (text.trim() ? text.split(',').map((one) => one.trim()) : []);

export function ProxyPage() {
  const proxy = useSettings((settings) => settings.proxy);
  const change = (some: Partial<ProxySettings>) => changeSettings({ proxy: { ...proxy, ...some } });
  return (
    <>
      <Group>
        <Line
          title={t('Đi qua proxy')}
          hint={
            {
              system: t('Dùng proxy của hệ điều hành và các biến HTTP_PROXY, HTTPS_PROXY.'),
              custom: t('Mọi request đi qua proxy đặt ở dưới.'),
              off: t('Luôn nối thẳng tới server.'),
            }[proxy.mode]
          }
        >
          <Segmented<ProxyMode>
            size="md"
            label={t('Đi qua proxy')}
            value={proxy.mode}
            options={[
              { value: 'system', label: t('Theo hệ thống') },
              { value: 'custom', label: t('Tự đặt') },
              { value: 'off', label: t('Không') },
            ]}
            onChange={(mode) => change({ mode })}
          />
        </Line>
      </Group>
      {proxy.mode === 'custom' && (
        <div className={styles.card}>
          <div className={styles.pair}>
            <Field id="proxy-kind" label={t('Loại')}>
              <Select
                id="proxy-kind"
                label={t('Loại')}
                value={proxy.kind}
                options={kinds()}
                onChange={(kind) => change({ kind })}
              />
            </Field>
            <span />
            <TextField
              label={t('Máy chủ')}
              mono
              value={proxy.host}
              placeholder="proxy.example.com"
              onChange={(host) => change({ host })}
            />
            <NumberField
              label={t('Cổng')}
              value={proxy.port}
              max={65535}
              onChange={(port) => change({ port: port ?? 0 })}
            />
          </div>
          <div className={styles.pair}>
            <TextField
              label={t('Tên đăng nhập')}
              value={proxy.username}
              onChange={(username) => change({ username })}
            />
            <SecretSetting name="proxy" label={t('Mật khẩu')} />
          </div>
          <TextField
            label={t('Địa chỉ đi thẳng, không qua proxy')}
            mono
            value={proxy.bypass.join(', ')}
            placeholder="localhost, 127.0.0.1, *.noi-bo.vn"
            hint={t('Cách nhau bằng dấu phẩy, dùng được dấu *.')}
            onChange={(text) => change({ bypass: splitList(text) })}
          />
          {proxy.kind === 'http' && (
            <SwitchLine>
              <Switch
                label={t('Mở đường hầm cả với http://')}
                hint={t('Bình thường chỉ https:// mới đi qua đường hầm CONNECT.')}
                checked={proxy.tunnel}
                onChange={(tunnel) => change({ tunnel })}
              />
            </SwitchLine>
          )}
        </div>
      )}
    </>
  );
}
