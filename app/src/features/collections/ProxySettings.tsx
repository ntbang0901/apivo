import { Eye, EyeOff, ShieldAlert } from 'lucide-react';
import { useRef, useState } from 'react';
import { VariableField } from '@/editor/VariableField';
import type { ParentLevel, ProxyChoice, SendSettings, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { moveToSecret } from '../parts/secrets';
import styles from './ProxySettings.module.css';

interface Props {
  id: string;
  settings: SendSettings;
  levels: ParentLevel[];
  variables: VisibleVariable[];
  onChange: (settings: SendSettings) => void;
}

type Custom = Extract<ProxyChoice, { mode: 'custom' }>;
type Mode = 'inherit' | ProxyChoice['mode'];

/** The collection's or folder's own route for its requests. The command line follows it too. */
export function ProxySettings({ id, settings, levels, variables, onChange }: Props) {
  const { proxy, ...rest } = settings;
  const set = (proxy: ProxyChoice | null) => onChange(proxy ? { ...rest, proxy } : rest);
  /** Trying another option and coming back keeps the address already typed. */
  const typed = useRef<Custom>({ mode: 'custom', url: '' });
  if (proxy?.mode === 'custom') typed.current = proxy;
  const choose = (mode: Mode) =>
    set(mode === 'inherit' ? null : mode === 'direct' ? { mode } : typed.current);
  return (
    <section className={styles.proxy} aria-labelledby="proxy-title">
      <h3 id="proxy-title" className={styles.title}>
        {t('Proxy')}
      </h3>
      <Select
        label={t('Proxy for requests inside')}
        value={(proxy?.mode ?? 'inherit') as Mode}
        options={[
          { value: 'inherit', label: inheritedLabel(levels) },
          { value: 'direct', label: t('No proxy') },
          { value: 'custom', label: t('Own proxy') },
        ]}
        onChange={choose}
      />
      {proxy?.mode === 'custom' && (
        <CustomProxy id={id} proxy={proxy} variables={variables} onChange={set} />
      )}
    </section>
  );
}

function inheritedLabel(levels: ParentLevel[]): string {
  const from = levels.find((level) => level.settings.proxy);
  const proxy = from?.settings.proxy;
  if (!from || !proxy) return t('Use the app setting');
  // A user name and password typed into the address are not shown here.
  const way = proxy.mode === 'direct' ? t('no proxy') : proxy.url.replace(/^(\w+:\/\/)?.*@/, '$1');
  return t('From {name}: {value}', { name: from.name, value: way });
}

/** Typed directly rather than through `{{variables}}`, so it stays in the file as is. */
const isWritten = (text: string | undefined) => !!text?.trim() && !text.includes('{{');

interface CustomProps {
  id: string;
  proxy: Custom;
  variables: VisibleVariable[];
  onChange: (proxy: Custom) => void;
}

function CustomProxy({ id, proxy, variables, onChange }: CustomProps) {
  const [seen, setSeen] = useState(false);
  const { url, username, password } = proxy;
  const edit = (change: Partial<Custom>) => onChange({ ...proxy, ...change });
  const field = (
    label: string,
    key: 'url' | 'username' | 'password',
    more?: { placeholder?: string; masked?: boolean },
  ) => (
    <VariableField
      label={label}
      value={proxy[key] ?? ''}
      onChange={(value) => edit({ [key]: value })}
      variables={variables}
      place={`/settings/proxy/${key}`}
      {...more}
    />
  );
  const hasLogin = /\/\/[^/{}]*:[^/{}]*@|^[^/{}]+:[^/{}]*@/.test(url);
  return (
    <div className={styles.fields}>
      <span>{t('Proxy URL')}</span>
      {field(t('Proxy URL'), 'url', { placeholder: 'http://proxy.congty.vn:8080' })}
      <span>{t('Username')}</span>
      {field(t('Username'), 'username')}
      <span>{t('Password')}</span>
      <div className={styles.password}>
        {field(t('Password'), 'password', { masked: !seen && isWritten(password) })}
        <IconButton
          label={seen ? t('Hide value') : t('Show value')}
          icon={seen ? EyeOff : Eye}
          onClick={() => setSeen(!seen)}
        />
      </div>
      <p className={styles.hint}>
        {username || password
          ? t('The URL may start with http://, socks4:// or socks5://.')
          : t(
              "The URL may start with http://, socks4:// or socks5://. Leave the username empty if the proxy doesn't ask for one.",
            )}
      </p>
      {(isWritten(password) || hasLogin) && (
        <div className={styles.warning}>
          <Banner
            kind="warn"
            actions={
              isWritten(password) && (
                <Button
                  size="sm"
                  icon={ShieldAlert}
                  onClick={async () => {
                    const moved = await moveToSecret({
                      name: 'mat-khau-proxy',
                      value: password ?? '',
                      place: id,
                    });
                    if (moved) edit({ password: moved });
                  }}
                >
                  {t('Move to a secret variable')}
                </Button>
              )
            }
          >
            {hasLogin
              ? t(
                  'A password written in the URL will be in the workspace files. Put the username and password in their own fields, using a secret variable.',
                )
              : t(
                  'This password will be in the workspace files, where anyone who can read them sees it.',
                )}
          </Banner>
        </div>
      )}
    </div>
  );
}
