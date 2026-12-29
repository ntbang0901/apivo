import type { KeystoreTools, PasswordKind } from '@/engine/api';
import { t } from '@/i18n';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { type Draft, sendsPlain, type VaultMethod } from './draft';
import { Advanced, Choice, type FieldsProps, Secret } from './fields';

/** The least work first: with a token file already on the machine there is nothing to do. */
function methods(tools: KeystoreTools | null) {
  const file = {
    value: 'tokenFile' as const,
    label: t('Token of the vault command (~/.vault-token)'),
    description: tools?.vaultTokenFile
      ? t('Found on this machine')
      : t('Read when needed, not copied'),
  };
  const browser = {
    value: 'oidc' as const,
    label: t('Sign in with the browser (OIDC)'),
    description: t('Same as vault login'),
  };
  const rest: { value: VaultMethod; label: string; description?: string }[] = [
    { value: 'token', label: t('Paste a token') },
    { value: 'password', label: t('Username and password (userpass, LDAP, Okta)') },
    { value: 'appRole', label: 'AppRole' },
    { value: 'jwt', label: t('JWT from your own provider') },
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
      {text('address', t('URL'), 'https://vault.example.com:8200')}
      {sendsPlain(address) && (
        <Banner kind="warn">
          {t('An http:// address outside this machine: the token crosses the network unencrypted.')}
        </Banner>
      )}
      <Choice
        label={t('Sign-in method')}
        value={method}
        options={methods(tools)}
        onChange={(method) => change({ method })}
      />
      {method === 'token' && <Secret {...props} name="token" label="Token" />}
      {method === 'oidc' && text('role', 'Role', undefined, t("Empty uses Vault's default role."))}
      {method === 'password' && (
        <>
          <Choice<PasswordKind>
            label={t('Type')}
            value={draft.engine}
            options={[
              { value: 'userpass', label: 'Userpass' },
              { value: 'ldap', label: 'LDAP' },
              { value: 'okta', label: 'Okta' },
            ]}
            onChange={(engine) => change({ engine })}
          />
          {text('username', t('Username'))}
          <Secret
            {...props}
            name="password"
            label={t('Password')}
            hint={t("Empty means the app asks when needed and doesn't keep it.")}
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
          {text('scope', 'Scope', 'openid', t('openid is always added.'))}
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
            t('Mount of the sign-in method'),
            { oidc: 'oidc', password: draft.engine, appRole: 'approle', jwt: 'jwt' }[
              method as 'oidc'
            ],
          )}
        {(method === 'oidc' || method === 'jwt') &&
          text(
            'redirect',
            t('Callback URL'),
            method === 'oidc' ? 'http://localhost:8250/oidc/callback' : 'http://127.0.0.1/callback',
            t("Must be on the provider's allowed list."),
          )}
        <Checkbox
          label={t("Don't verify Vault's certificate")}
          checked={draft.skipVerify}
          onChange={(skipVerify) => change({ skipVerify })}
        />
        {draft.skipVerify && (
          <Banner kind="warn">
            {t(
              "Anyone who can get in the middle of the network will get the token. Prefer adding your company's CA on the Certificates page.",
            )}
          </Banner>
        )}
      </Advanced>
    </>
  );
}
