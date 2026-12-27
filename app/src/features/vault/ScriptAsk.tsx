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
    read: t('đọc “{name}”', { name }),
    write: t('ghi vào “{name}”', { name }),
    remove: t('xóa giá trị của “{name}”', { name }),
  }[action];
  return (
    <ScriptQuestion
      title={t('Cho script dùng két?')}
      about={about}
      wants={wants}
      more={
        others.length > 0 && (
          <>
            <dt>{t('Cũng nhắc tới')}</dt>
            <dd>{others.join(', ')}</dd>
          </>
        )
      }
      risk={t(
        'Script đọc được giá trị thì có thể gửi nó đi. Danh sách máy của mục vẫn có tác dụng, trừ khi script đã biến đổi giá trị.',
      )}
      close={close}
      later={later}
    />
  );
}
