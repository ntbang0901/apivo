import { ChevronDown, RotateCw } from 'lucide-react';
import { useContext, useRef, useState } from 'react';
import { ItemContext } from '@/editor/place';
import type { AuthDoc, AwsProfileView, JsonValue } from '@/engine/api';
import { call } from '@/engine/client';
import { AuthParams, AuthRow } from '@/features/parts/AuthParams';
import { awsv4, isFromProfile } from '@/features/parts/oauth/aws';
import { useLoaded } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import type { AuthPanelProps } from '@/shell/registry';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { composeAuth } from './compose';
import { TokenCard } from './TokenCard';

const TYPED = ['accessKey', 'secretKey', 'sessionToken'];
const [PROFILE, ...OTHERS] = awsv4.params;
const NAME = PROFILE ? [PROFILE] : [];

export function AwsPanel({ auth, onChange, variables, place }: AuthPanelProps) {
  const id = useContext(ItemContext);
  const isProfile = isFromProfile(auth);
  const change = (key: string, value: JsonValue) => onChange({ ...auth, [key]: value });
  /** Ô của cách kia rời khỏi file, nhưng còn ở đây để đổi lại thì không phải gõ lại. */
  const away = useRef<Partial<AuthDoc>>({});
  const choose = (from: string) => {
    const wantsProfile = from === 'profile';
    if (wantsProfile === isProfile) return;
    const leaving = wantsProfile ? TYPED : ['profile'];
    const entries = Object.entries(auth);
    const back = away.current;
    away.current = Object.fromEntries(entries.filter(([key]) => leaving.includes(key)));
    const kept = Object.fromEntries(entries.filter(([key]) => !leaving.includes(key)));
    onChange({ ...(wantsProfile ? { profile: '' } : {}), ...back, ...kept, type: auth.type });
  };
  const shared = { auth, variables, place, onChange: change };
  const regionOfProfile = (param: (typeof OTHERS)[number]) =>
    isProfile && param.key === 'region'
      ? { ...param, placeholder: '', hint: () => t('Để trống thì dùng vùng ghi trong profile.') }
      : param;
  return (
    <>
      <AuthRow label={t('Lấy khóa từ')}>
        <Select
          label={t('Lấy khóa từ')}
          value={isProfile ? 'profile' : 'typed'}
          options={[
            {
              value: 'typed',
              label: t('Khóa điền ở đây'),
              description: t('Access key và secret key, nên để trong biến bí mật.'),
            },
            {
              value: 'profile',
              label: t('Profile trên máy này'),
              description: t('Đọc ~/.aws như AWS CLI, đăng nhập được bằng AWS SSO.'),
            },
          ]}
          onChange={choose}
        />
      </AuthRow>
      {isProfile && (
        <>
          <AuthParams params={NAME} {...shared} />
          <Profiles onPick={(name) => change('profile', name)} />
        </>
      )}
      <AuthParams key={String(isProfile)} params={OTHERS.map(regionOfProfile)} {...shared}>
        {isProfile && <TokenCard auth={auth} request={composeAuth(id, auth, place)} />}
      </AuthParams>
    </>
  );
}

/** Các profile đang có trên máy, để khỏi phải nhớ tên. */
function Profiles({ onPick }: { onPick: (name: string) => void }) {
  const [round, setRound] = useState(0);
  const { value, problem } = useLoaded(String(round), () => call('login.profiles', {}));
  const again = () => setRound(round + 1);
  return (
    <AuthRow label="">
      {problem ? (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" icon={RotateCw} onClick={again}>
              {t('Đọc lại')}
            </Button>
          }
        >
          {sentence(problem)}
        </Banner>
      ) : (
        <div>
          <Menu
            items={[
              ...(value ?? []).map((profile) => ({
                label: profile.name,
                hint: about(profile),
                onSelect: () => onPick(profile.name),
              })),
              '-',
              { label: t('Đọc lại ~/.aws'), icon: RotateCw, onSelect: again },
            ]}
          >
            <Button size="sm" busy={value === null}>
              {t('Chọn profile')}
              <ChevronDown size={13} aria-hidden />
            </Button>
          </Menu>
        </div>
      )}
    </AuthRow>
  );
}

/** Profile chưa dùng được vẫn chọn được, vì lý do đầy đủ hiện ngay dưới các ô. */
const about = ({ region, needsLogin, problem }: AwsProfileView): string =>
  problem ? t('Chưa dùng được') : [needsLogin && 'SSO', region].filter(Boolean).join(' · ');
