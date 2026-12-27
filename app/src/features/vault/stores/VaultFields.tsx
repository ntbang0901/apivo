import type { KeystoreTools, PasswordKind } from '@/engine/api';
import { t } from '@/i18n';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { type Draft, sendsPlain, type VaultMethod } from './draft';
import { Advanced, Choice, type FieldsProps, Secret } from './fields';

/** Cách ít việc nhất đứng đầu: có file token sẵn trên máy thì không phải làm gì. */
function methods(tools: KeystoreTools | null) {
  const file = {
    value: 'tokenFile' as const,
    label: t('Token của lệnh vault (~/.vault-token)'),
    description: tools?.vaultTokenFile ? t('Đã thấy trên máy này') : t('Đọc lúc cần, không chép'),
  };
  const browser = {
    value: 'oidc' as const,
    label: t('Đăng nhập trên trình duyệt (OIDC)'),
    description: t('Như lệnh vault login'),
  };
  const rest: { value: VaultMethod; label: string; description?: string }[] = [
    { value: 'token', label: t('Dán token') },
    { value: 'password', label: t('Tên và mật khẩu (userpass, LDAP, Okta)') },
    { value: 'appRole', label: 'AppRole' },
    { value: 'jwt', label: t('JWT từ nhà cung cấp riêng') },
  ];
  return tools?.vaultTokenFile ? [file, browser, ...rest] : [browser, ...rest, file];
}

export function VaultFields({ tools, ...props }: FieldsProps & { tools: KeystoreTools | null }) {
  const { draft, change } = props;
  const text = (name: keyof Draft, label: string, placeholder?: string, hint?: string) => (
    <TextField
      label={label}
      value={draft[name] as string}
      placeholder={placeholder}
      hint={hint}
      mono
      onChange={(value) => change({ [name]: value })}
    />
  );
  const { method, address } = draft;
  return (
    <>
      {text('address', t('Địa chỉ'), 'https://vault.example.com:8200')}
      {sendsPlain(address) && (
        <Banner kind="warn">
          {t('Địa chỉ http:// ngoài máy này: token đi qua mạng không mã hóa.')}
        </Banner>
      )}
      <Choice
        label={t('Cách đăng nhập')}
        value={method}
        options={methods(tools)}
        onChange={(method) => change({ method })}
      />
      {method === 'token' && <Secret {...props} name="token" label="Token" />}
      {method === 'oidc' &&
        text('role', 'Role', undefined, t('Để trống là role mặc định của Vault.'))}
      {method === 'password' && (
        <>
          <Choice<PasswordKind>
            label={t('Loại')}
            value={draft.engine}
            options={[
              { value: 'userpass', label: 'Userpass' },
              { value: 'ldap', label: 'LDAP' },
              { value: 'okta', label: 'Okta' },
            ]}
            onChange={(engine) => change({ engine })}
          />
          {text('username', t('Tên đăng nhập'))}
          <Secret
            {...props}
            name="password"
            label={t('Mật khẩu')}
            hint={t('Để trống thì app hỏi khi cần và không cất lại.')}
          />
        </>
      )}
      {method === 'appRole' && (
        <>
          {text('roleId', 'Role ID')}
          <Secret {...props} name="secretId" label="Secret ID" />
        </>
      )}
      {method === 'jwt' && (
        <>
          {text('issuer', 'Issuer', 'https://login.example.com')}
          {text('clientId', 'Client ID')}
          {text('scope', 'Scope', 'openid', t('openid luôn được thêm vào.'))}
          {text('role', 'Role')}
        </>
      )}
      <Advanced
        filled={Boolean(draft.namespace || draft.mount || draft.redirect || draft.skipVerify)}
      >
        {text('namespace', 'Namespace')}
        {['oidc', 'password', 'appRole', 'jwt'].includes(method) &&
          text(
            'mount',
            t('Mount của cách đăng nhập'),
            { oidc: 'oidc', password: draft.engine, appRole: 'approle', jwt: 'jwt' }[
              method as 'oidc'
            ],
          )}
        {(method === 'oidc' || method === 'jwt') &&
          text(
            'redirect',
            t('Địa chỉ callback'),
            method === 'oidc' ? 'http://localhost:8250/oidc/callback' : 'http://127.0.0.1/callback',
            t('Phải nằm trong danh sách được phép của nhà cung cấp.'),
          )}
        <Checkbox
          label={t('Không kiểm chứng chỉ của Vault')}
          checked={draft.skipVerify}
          onChange={(skipVerify) => change({ skipVerify })}
        />
        {draft.skipVerify && (
          <Banner kind="warn">
            {t(
              'Ai chen được vào đường mạng sẽ lấy được token. Nên thêm CA của công ty ở trang Chứng chỉ thay cho tùy chọn này.',
            )}
          </Banner>
        )}
      </Advanced>
    </>
  );
}
