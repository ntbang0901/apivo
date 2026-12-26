import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { Ask } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import styles from './dialogs.module.css';

type About = Extract<Ask['about'], { type: 'script' }>;
export type Allowed = 'once' | 'always' | 'deny';

interface Props {
  about: About;
  close: (answer: Allowed) => void;
  /** Cất câu hỏi đi để xem cái khác, chỉ khi có chỗ mở lại. */
  later: (() => void) | undefined;
}

/** Hỏi có cho script dùng két không. Nút an toàn nhận phím trước, để Enter lỡ tay không cho phép gì. */
export function ScriptAsk({ about, close, later }: Props) {
  const { owner, single, place, source, phase, request, action, names, changed } = about;
  const [name = '', ...others] = names;
  const wants = {
    read: t('đọc “{name}”', { name }),
    write: t('ghi vào “{name}”', { name }),
    remove: t('xóa giá trị của “{name}”', { name }),
  }[action];
  const [isReading, setIsReading] = useState(changed);
  return (
    <Dialog
      size="md"
      title={t('Cho script dùng két?')}
      onClose={() => close('deny')}
      onDismiss={later}
      // Đang chạy cả collection thì bấm lỡ ra ngoài không được thành lời từ chối.
      steady={later !== undefined}
      extra={
        <div className={styles.answers}>
          {later && (
            <Button variant="ghost" onClick={later}>
              {t('Để sau')}
            </Button>
          )}
          <Button data-first-focus onClick={() => close('deny')}>
            {t('Từ chối')}
          </Button>
          <Button onClick={() => close('always')}>
            {single ? t('Luôn cho phép với request này') : t('Luôn cho phép với collection này')}
          </Button>
          <Button variant="primary" onClick={() => close('once')}>
            {t('Cho phép lần này')}
          </Button>
        </div>
      }
    >
      {changed && (
        <Banner kind="warn">
          {single
            ? t(
                'Request này đã được luôn cho phép, nhưng script bên dưới mới có hoặc bị sửa ở ngoài app, ví dụ khi lấy bản mới từ Git. Hãy đọc nó trước khi cho phép.',
              )
            : t(
                'Collection này đã được luôn cho phép, nhưng script bên dưới mới có hoặc bị sửa ở ngoài app, ví dụ khi lấy bản mới từ Git. Hãy đọc nó trước khi cho phép.',
              )}
        </Banner>
      )}
      <dl className={styles.facts}>
        <dt>{t('Script muốn')}</dt>
        <dd>{wants}</dd>
        <dt>{t('Nằm ở')}</dt>
        <dd>
          {phase === 'beforeRequest'
            ? t('{place}, phần trước khi gửi', { place })
            : t('{place}, phần sau khi nhận', { place })}
        </dd>
        {request !== place && (
          <>
            <dt>{t('Đang chạy')}</dt>
            <dd>{request}</dd>
          </>
        )}
        {!single && (
          <>
            <dt>Collection</dt>
            <dd>{owner}</dd>
          </>
        )}
        {others.length > 0 && (
          <>
            <dt>{t('Cũng nhắc tới')}</dt>
            <dd>{others.join(', ')}</dd>
          </>
        )}
      </dl>
      <details open={isReading} onToggle={({ currentTarget }) => setIsReading(currentTarget.open)}>
        <summary>{t('Xem script')}</summary>
        {isReading && (
          <CodeEditor
            label={t('Nội dung script')}
            value={source}
            language="javascript"
            fit
            className={styles.script}
          />
        )}
      </details>
      <p className={styles.words}>
        {t(
          'Script đọc được giá trị thì có thể gửi nó đi. Danh sách máy của mục vẫn có tác dụng, trừ khi script đã biến đổi giá trị.',
        )}
      </p>
    </Dialog>
  );
}
