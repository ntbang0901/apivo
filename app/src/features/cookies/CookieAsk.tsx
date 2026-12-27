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
      title={t('Cho script đọc cookie?')}
      about={about}
      wants={t('đọc cookie của {host}', { host: about.host })}
      risk={t(
        'Cookie thường là phiên đăng nhập. Script đọc được thì có thể gửi nó đi và dùng tài khoản của bạn ở {host}.',
        { host: about.host },
      )}
      close={close}
      later={later}
    />
  );
}
