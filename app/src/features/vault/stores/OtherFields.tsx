import { RotateCcw } from 'lucide-react';
import type { KeystoreTools } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { type Draft, sendsPlain } from './draft';
import { Advanced, Choice, type FieldsProps, Secret } from './fields';
import { TEMPLATES } from './kinds';

type Props = FieldsProps & { tools: KeystoreTools | null };

function textOf({ draft, change }: FieldsProps) {
  return (name: keyof Draft, label: string, placeholder?: string, hint?: string) => (
    <TextField
      label={label}
      value={draft[name] as string}
      placeholder={placeholder}
      hint={hint}
      mono
      onChange={(value) => change({ [name]: value })}
    />
  );
}

export function AwsFields({ tools, ...props }: Props) {
  const { draft, change } = props;
  const text = textOf(props);
  const profiles = tools?.awsProfiles ?? [];
  const chosen = profiles.find(({ name }) => name === draft.profile);
  const gone = { value: draft.profile, label: draft.profile || 'default' };
  return (
    <>
      <Choice
        label={t('AWS keys from')}
        value={draft.keySource}
        options={[
          {
            value: 'profile',
            label: t('Profile in ~/.aws'),
            description: profiles.length
              ? t('Found on this machine')
              : t('No profile found on this machine yet'),
          },
          { value: 'typed', label: t('Type an access key') },
        ]}
        onChange={(keySource) => change({ keySource })}
      />
      {draft.keySource === 'profile' ? (
        profiles.length ? (
          <Choice
            label="Profile"
            value={draft.profile}
            options={[
              ...(chosen ? [] : [{ ...gone, description: t('Not found on this machine') }]),
              ...profiles.map(({ name, needsLogin }) => ({
                value: name,
                label: name,
                ...(needsLogin ? { description: t('Signs in with SSO') } : {}),
              })),
            ]}
            hint={chosen?.problem ?? t('Keys are read when needed and never copied into the app.')}
            onChange={(profile) => change({ profile })}
          />
        ) : (
          text(
            'profile',
            'Profile',
            'default',
            t('Keys are read when needed and never copied into the app.'),
          )
        )
      ) : (
        <>
          {text('accessKeyId', 'Access key ID')}
          <Secret {...props} name="secretAccessKey" label="Secret access key" />
          <Secret {...props} name="sessionToken" label={t('Session token (for temporary keys)')} />
        </>
      )}
      {text(
        'region',
        t('Region'),
        'ap-southeast-1',
        t("Empty uses the profile's region. A region in the ARN wins over this box."),
      )}
      <Advanced filled={Boolean(draft.mfaSerial || draft.roleArn || draft.endpoint)}>
        {text(
          'mfaSerial',
          t('MFA device'),
          'arn:aws:iam::123456789012:mfa/ten',
          t('With an MFA device the app asks for a 6-digit code, once every 8 hours.'),
        )}
        {text('roleArn', 'Role ARN', 'arn:aws:iam::123456789012:role/doc-secret')}
        {text(
          'endpoint',
          t('Custom endpoint'),
          'http://localhost:4566',
          t('LocalStack, VPC endpoint.'),
        )}
        {sendsPlain(draft.endpoint) && (
          <Banner kind="warn">
            {t('An http:// address outside this machine: the keys cross the network unencrypted.')}
          </Banner>
        )}
      </Advanced>
    </>
  );
}

interface ToolProps extends Props {
  /** Looks for the program on the machine again. */
  lookAgain: () => void;
}

export function OnePasswordFields({ tools, lookAgain, ...props }: ToolProps) {
  const { draft, change } = props;
  const text = textOf(props);
  return (
    <>
      {tools && !tools.found.includes('op') && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" icon={RotateCcw} onClick={lookAgain}>
              {t('Check again')}
            </Button>
          }
        >
          {t(
            "The op command wasn't found. Install the 1Password CLI, on macOS: brew install 1password-cli.",
          )}
        </Banner>
      )}
      <Choice
        label={t('Sign-in method')}
        value={draft.signIn}
        options={[
          {
            value: 'app',
            label: t('1Password app on this machine'),
            description: t('The 1Password app asks for your fingerprint when needed'),
          },
          { value: 'serviceAccount', label: 'Service account token' },
        ]}
        onChange={(signIn) => change({ signIn })}
      />
      {draft.signIn === 'app' ? (
        text(
          'account',
          t('Account'),
          'congty.1password.com',
          t('Only needed when this machine has several accounts.'),
        )
      ) : (
        <Secret {...props} name="serviceAccountToken" label="Service account token" />
      )}
    </>
  );
}

export function CommandFields({ tools, lookAgain: _, ...props }: ToolProps) {
  const { draft, change } = props;
  const text = textOf(props);
  const current = TEMPLATES.find(({ line }) => line === draft.line)?.label ?? '';
  return (
    <>
      <Choice
        label={t('Template')}
        value={current}
        options={[
          ...TEMPLATES.map(({ label, tool }) => ({
            value: label,
            label,
            ...(tools?.found.includes(tool) ? { description: t('Found on this machine') } : {}),
          })),
          { value: '', label: t('Write my own') },
        ]}
        onChange={(label) => {
          const found = TEMPLATES.find((one) => one.label === label);
          change({ line: found?.line ?? '', field: found?.field ?? '' });
        }}
      />
      {text(
        'line',
        t('Command line'),
        'pass show {name}',
        t(
          "{place} is replaced by each item's location. The command runs directly, not through a shell, so there are no pipes or variables.",
          { place: '{name}' },
        ),
      )}
      {text(
        'field',
        t('JSON field'),
        'value',
        t('Fill in when the command prints JSON. Empty takes all of the output.'),
      )}
    </>
  );
}
