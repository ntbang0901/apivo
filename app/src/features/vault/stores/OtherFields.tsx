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
        label={t('Khóa AWS lấy từ')}
        value={draft.keySource}
        options={[
          {
            value: 'profile',
            label: t('Profile trong ~/.aws'),
            description: profiles.length
              ? t('Đã thấy trên máy này')
              : t('Chưa thấy profile nào trên máy này'),
          },
          { value: 'typed', label: t('Gõ access key') },
        ]}
        onChange={(keySource) => change({ keySource })}
      />
      {draft.keySource === 'profile' ? (
        profiles.length ? (
          <Choice
            label="Profile"
            value={draft.profile}
            options={[
              ...(chosen ? [] : [{ ...gone, description: t('Không thấy trên máy này') }]),
              ...profiles.map(({ name, needsLogin }) => ({
                value: name,
                label: name,
                ...(needsLogin ? { description: t('Đăng nhập bằng SSO') } : {}),
              })),
            ]}
            hint={chosen?.problem ?? t('Khóa được đọc lúc cần, không chép vào app.')}
            onChange={(profile) => change({ profile })}
          />
        ) : (
          text('profile', 'Profile', 'default', t('Khóa được đọc lúc cần, không chép vào app.'))
        )
      ) : (
        <>
          {text('accessKeyId', 'Access key ID')}
          <Secret {...props} name="secretAccessKey" label="Secret access key" />
          <Secret {...props} name="sessionToken" label={t('Session token (nếu là khóa tạm)')} />
        </>
      )}
      {text(
        'region',
        t('Vùng'),
        'ap-southeast-1',
        t('Để trống thì theo profile. Vùng ghi trong ARN thắng ô này.'),
      )}
      <Advanced filled={Boolean(draft.mfaSerial || draft.roleArn || draft.endpoint)}>
        {text(
          'mfaSerial',
          t('Thiết bị MFA'),
          'arn:aws:iam::123456789012:mfa/ten',
          t('Có thiết bị MFA thì app hỏi mã 6 số, mỗi 8 giờ một lần.'),
        )}
        {text('roleArn', 'Role ARN', 'arn:aws:iam::123456789012:role/doc-secret')}
        {text(
          'endpoint',
          t('Địa chỉ riêng'),
          'http://localhost:4566',
          t('LocalStack, VPC endpoint.'),
        )}
        {sendsPlain(draft.endpoint) && (
          <Banner kind="warn">
            {t('Địa chỉ http:// ngoài máy này: khóa đi qua mạng không mã hóa.')}
          </Banner>
        )}
      </Advanced>
    </>
  );
}

interface ToolProps extends Props {
  /** Tìm lại chương trình trên máy. */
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
              {t('Tìm lại')}
            </Button>
          }
        >
          {t('Chưa thấy lệnh op. Cài 1Password CLI, trên macOS: brew install 1password-cli.')}
        </Banner>
      )}
      <Choice
        label={t('Cách đăng nhập')}
        value={draft.signIn}
        options={[
          {
            value: 'app',
            label: t('App 1Password trên máy'),
            description: t('App 1Password tự hỏi vân tay khi cần'),
          },
          { value: 'serviceAccount', label: 'Service account token' },
        ]}
        onChange={(signIn) => change({ signIn })}
      />
      {draft.signIn === 'app' ? (
        text(
          'account',
          t('Tài khoản§một'),
          'congty.1password.com',
          t('Chỉ cần khi máy có nhiều tài khoản.'),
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
        label={t('Mẫu')}
        value={current}
        options={[
          ...TEMPLATES.map(({ label, tool }) => ({
            value: label,
            label,
            ...(tools?.found.includes(tool) ? { description: t('Đã thấy trên máy này') } : {}),
          })),
          { value: '', label: t('Tự viết') },
        ]}
        onChange={(label) => {
          const found = TEMPLATES.find((one) => one.label === label);
          change({ line: found?.line ?? '', field: found?.field ?? '' });
        }}
      />
      {text(
        'line',
        t('Dòng lệnh'),
        'kho get {name}',
        t(
          '{place} được thay bằng chỗ lấy của từng mục. Lệnh chạy thẳng, không qua shell, nên không có ống dẫn hay biến.',
          { place: '{name}' },
        ),
      )}
      {text(
        'field',
        t('Trường JSON'),
        'value',
        t('Điền khi lệnh in ra JSON. Để trống là lấy cả chữ in ra.'),
      )}
    </>
  );
}
