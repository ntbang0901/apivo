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

/** Đường đi riêng của request trong collection hoặc folder này. Dòng lệnh cũng đi theo. */
export function ProxySettings({ id, settings, levels, variables, onChange }: Props) {
  const { proxy, ...rest } = settings;
  const set = (proxy: ProxyChoice | null) => onChange(proxy ? { ...rest, proxy } : rest);
  /** Chọn thử cách khác rồi quay lại thì địa chỉ đã gõ còn đó. */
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
        label={t('Proxy cho request bên trong')}
        value={(proxy?.mode ?? 'inherit') as Mode}
        options={[
          { value: 'inherit', label: inheritedLabel(levels) },
          { value: 'direct', label: t('Không dùng proxy') },
          { value: 'custom', label: t('Proxy riêng') },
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
  if (!from || !proxy) return t('Theo cài đặt của app');
  // Tên và mật khẩu gõ liền trong địa chỉ thì không đưa ra đây.
  const way =
    proxy.mode === 'direct' ? t('không dùng proxy') : proxy.url.replace(/^(\w+:\/\/)?.*@/, '$1');
  return t('Theo {name}: {value}', { name: from.name, value: way });
}

/** Chữ gõ thẳng, không qua `{{biến}}`, nên sẽ nằm nguyên trong file. */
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
      <span>{t('Địa chỉ proxy')}</span>
      {field(t('Địa chỉ proxy'), 'url', { placeholder: 'http://proxy.congty.vn:8080' })}
      <span>{t('Tên đăng nhập')}</span>
      {field(t('Tên đăng nhập'), 'username')}
      <span>{t('Mật khẩu')}</span>
      <div className={styles.password}>
        {field(t('Mật khẩu'), 'password', { masked: !seen && isWritten(password) })}
        <IconButton
          label={seen ? t('Che giá trị') : t('Hiện giá trị')}
          icon={seen ? EyeOff : Eye}
          onClick={() => setSeen(!seen)}
        />
      </div>
      <p className={styles.hint}>
        {username || password
          ? t('Địa chỉ nhận http://, socks4:// và socks5://.')
          : t('Địa chỉ nhận http://, socks4:// và socks5://. Bỏ trống tên nếu proxy không hỏi.')}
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
                  {t('Cất vào biến bí mật')}
                </Button>
              )
            }
          >
            {hasLogin
              ? t(
                  'Mật khẩu ghi trong địa chỉ sẽ nằm trong file của workspace. Hãy ghi tên và mật khẩu vào hai ô riêng, dùng biến bí mật.',
                )
              : t('Mật khẩu này sẽ nằm trong file của workspace, ai đọc được file là thấy.')}
          </Banner>
        </div>
      )}
    </div>
  );
}
