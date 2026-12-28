import type { Ask } from '@/engine/api';
import { t } from '@/i18n';
import { type Allowed, ScriptQuestion } from '../parts/ScriptQuestion';

type About = Extract<Ask['about'], { type: 'cookies' }>;

interface Props {
  about: About;
  close: (answer: Allowed) => void;
  later: (() => void) | undefined;
}

export function CookieAsk({ about, close, later }: Props) {
  return (
    <ScriptQuestion
      title={t('Let a script read cookies?')}
      about={about}
      wants={t('read the cookies of {host}', { host: about.host })}
      risk={t(
        'Cookies are often signed-in sessions. A script that reads them can send them elsewhere and use your account on {host}.',
        { host: about.host },
      )}
      close={close}
      later={later}
    />
  );
}
