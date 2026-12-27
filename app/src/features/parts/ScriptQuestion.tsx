import { type ReactNode, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { ScriptPhase } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import styles from './ScriptQuestion.module.css';

export type Allowed = 'once' | 'always' | 'deny';

/** Script nào đang đòi, như phần ruột kể trong câu hỏi. */
export interface AskingScript {
  owner: string;
  single: boolean;
  place: string;
  source: string;
  phase: ScriptPhase;
  request: string;
  changed: boolean;
}

interface Props {
  title: string;
  about: AskingScript;
  /** Script muốn làm gì. */
  wants: string;
  /** Thêm vài dòng `dt` và `dd` sau những dòng chung. */
  more?: ReactNode;
  /** Cho phép thì điều gì có thể xảy ra. */
  risk: string;
  close: (answer: Allowed) => void;
  /** Cất câu hỏi đi để xem cái khác, chỉ khi có chỗ mở lại. */
  later: (() => void) | undefined;
}

/** Hỏi có cho script làm một việc không. Nút an toàn nhận phím trước, để Enter lỡ tay không cho phép gì. */
export function ScriptQuestion({ title, about, wants, more, risk, close, later }: Props) {
  const { owner, single, place, source, phase, request, changed } = about;
  const [isReading, setIsReading] = useState(changed);
  return (
    <Dialog
      size="md"
      title={title}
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
        {more}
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
      <p className={styles.risk}>{risk}</p>
    </Dialog>
  );
}
