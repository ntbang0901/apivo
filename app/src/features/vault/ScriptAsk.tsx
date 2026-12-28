import type { Ask } from '@/engine/api';
import { t } from '@/i18n';
import { type Allowed, ScriptQuestion } from '../parts/ScriptQuestion';

type About = Extract<Ask['about'], { type: 'script' }>;

interface Props {
  about: About;
  close: (answer: Allowed) => void;
  later: (() => void) | undefined;
}

export function ScriptAsk({ about, close, later }: Props) {
  const { action, names } = about;
  const [name = '', ...others] = names;
  const wants = {
    read: t('read “{name}”', { name }),
    write: t('write to “{name}”', { name }),
    remove: t('delete the value of “{name}”', { name }),
  }[action];
  return (
    <ScriptQuestion
      title={t('Let a script use the vault?')}
      about={about}
      wants={wants}
      more={
        others.length > 0 && (
          <>
            <dt>{t('Also mentions')}</dt>
            <dd>{others.join(', ')}</dd>
          </>
        )
      }
      risk={t(
        'A script that can read a value can send it somewhere. The host list still applies, unless the script has transformed the value.',
      )}
      close={close}
      later={later}
    />
  );
}
