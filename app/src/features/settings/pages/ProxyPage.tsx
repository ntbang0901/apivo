import type { ProxyMode, ProxySettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { Block, FlagLine, Group, Line } from '../Line';
import { SecretSetting } from '../SecretSetting';
import styles from './pages.module.css';

const kinds = () => [
  { value: 'http', label: 'HTTP' },
  { value: 'socks5h', label: t('SOCKS5, the proxy looks up addresses') },
  { value: 'socks5', label: 'SOCKS5' },
  { value: 'socks4a', label: t('SOCKS4a, the proxy looks up addresses') },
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
          of="proxy.mode"
          hint={
            {
              system: t(
                "Uses the operating system's proxy and the HTTP_PROXY and HTTPS_PROXY variables.",
              ),
              custom: t('Every request goes through the proxy below.'),
              off: t('Always connects straight to the server.'),
            }[proxy.mode]
          }
        >
          <Segmented<ProxyMode>
            size="md"
            label={t('Use a proxy')}
            value={proxy.mode}
            options={[
              { value: 'system', label: t('System') },
              { value: 'custom', label: t('Custom') },
              { value: 'off', label: t('Off§proxy') },
            ]}
            onChange={(mode) => change({ mode })}
          />
        </Line>
      </Group>
      {proxy.mode === 'custom' && (
        <Block title={t('Proxy host')}>
          <div className={styles.card}>
            <div className={styles.pair}>
              <Field id="proxy-kind" label={t('Type')}>
                <Select
                  id="proxy-kind"
                  label={t('Type')}
                  value={proxy.kind}
                  options={kinds()}
                  onChange={(kind) => change({ kind })}
                />
              </Field>
              <span />
              <TextField
                label={t('Host')}
                mono
                value={proxy.host}
                placeholder="proxy.example.com"
                onChange={(host) => change({ host })}
              />
              <NumberField
                label={t('Port')}
                value={proxy.port}
                max={65535}
                onChange={(port) => change({ port: port ?? 0 })}
              />
            </div>
            <div className={styles.pair}>
              <TextField
                label={t('Username')}
                value={proxy.username}
                onChange={(username) => change({ username })}
              />
              <SecretSetting name="proxy" label={t('Password')} />
            </div>
            <TextField
              label={t('Addresses that skip the proxy')}
              mono
              value={proxy.bypass.join(', ')}
              placeholder="localhost, 127.0.0.1, *.internal.example.com"
              hint={t('Separate them with commas. You can use *.')}
              onChange={(text) => change({ bypass: splitList(text) })}
            />
            {proxy.kind === 'http' && (
              <FlagLine
                of="proxy.tunnel"
                hint={t('Normally only https:// goes through a CONNECT tunnel.')}
              />
            )}
          </div>
        </Block>
      )}
    </>
  );
}
