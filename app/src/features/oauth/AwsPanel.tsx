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
  /** The other method's fields leave the file, but stay here so switching back needs no retyping. */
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
      ? {
          ...param,
          placeholder: '',
          hint: () => t('Leave empty to use the region in the profile.'),
        }
      : param;
  return (
    <>
      <AuthRow label={t('Keys from')}>
        <Select
          label={t('Keys from')}
          value={isProfile ? 'profile' : 'typed'}
          options={[
            {
              value: 'typed',
              label: t('Keys entered here'),
              description: t('Access key and secret key, best kept in secret variables.'),
            },
            {
              value: 'profile',
              label: t('A profile on this machine'),
              description: t('Reads ~/.aws the way the AWS CLI does. Works with AWS SSO.'),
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

/** The profiles on this machine, so names need not be remembered. */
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
              {t('Reload')}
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
              { label: t('Read ~/.aws again'), icon: RotateCw, onSelect: again },
            ]}
          >
            <Button size="sm" busy={value === null}>
              {t('Choose a profile')}
              <ChevronDown size={13} aria-hidden />
            </Button>
          </Menu>
        </div>
      )}
    </AuthRow>
  );
}

/** An unusable profile can still be chosen, since the full reason shows under the fields. */
const about = ({ region, needsLogin, problem }: AwsProfileView): string =>
  problem ? t('Not usable') : [needsLogin && 'SSO', region].filter(Boolean).join(' · ');
