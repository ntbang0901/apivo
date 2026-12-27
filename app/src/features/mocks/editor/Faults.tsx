import { useId, useRef } from 'react';
import { flash, useRevealWithin } from '@/editor/place';
import type { MockFaults } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { Field, NumberField } from '@/ui/TextField';
import styles from './Scenarios.module.css';

interface Props {
  /** Địa chỉ của phần này trong mock. */
  place: string;
  faults: MockFaults;
  onChange: (faults: MockFaults) => void;
}

type Numeric = 'delayMs' | 'delayMaxMs' | 'failFirst' | 'status' | 'perMinute' | 'chaosPercent';

/** Các lỗi giả của một kịch bản. */
export function Faults({ place, faults, onChange }: Props) {
  const own = useId();
  const only = useRef<HTMLTextAreaElement>(null);
  useRevealWithin(`${place}/only`, (rest) => {
    const field = only.current;
    const line = Number.parseInt(rest, 10);
    if (!field) return;
    const from = faults.only.slice(0, line).reduce((sum, one) => sum + one.length + 1, 0);
    field.focus();
    field.setSelectionRange(from, from + (faults.only[line]?.length ?? 0));
    field.scrollIntoView({ block: 'nearest' });
    flash(field);
  });
  const number = (key: Numeric, label: string, hint: string, max: number, unit?: string) => (
    <NumberField
      label={label}
      hint={hint}
      value={faults[key] ?? null}
      placeholder={t('Không')}
      // Mã dưới 200 không phải một câu trả lời lỗi.
      min={key === 'status' ? 200 : 0}
      max={max}
      {...(unit ? { unit } : {})}
      onChange={(value) => {
        const { [key]: _, ...others } = faults;
        onChange(value === null || value === 0 ? others : { ...others, [key]: value });
      }}
    />
  );
  return (
    <div className={styles.fields}>
      {number('delayMs', t('Chờ trước khi trả'), t('Giả lúc server chậm.'), 600_000, 'ms')}
      {number('delayMaxMs', t('Chờ nhiều nhất'), t('Có thì độ chờ là ngẫu nhiên.'), 600_000, 'ms')}
      {number('status', t('Trả status lỗi'), t('Ví dụ 500 hay 503.'), 599)}
      {number('failFirst', t('Chỉ lỗi vài lần đầu'), t('Sau đó trả bình thường.'), 1000)}
      {number('perMinute', t('Giới hạn mỗi phút'), t('Quá số này thì trả 429.'), 100_000)}
      {number('chaosPercent', t('Lỗi ngẫu nhiên'), t('Phần trăm lần gọi bị lỗi 5xx.'), 100, '%')}
      <div className={styles.wide}>
        <Field id={own} label={t('Cách làm đứt kết nối')}>
          <Select
            id={own}
            label={t('Cách làm đứt kết nối')}
            value={faults.end ?? ''}
            options={[
              { value: '', label: t('Không làm đứt') },
              { value: 'close', label: t('Đóng ngay, không trả gì') },
              { value: 'hang', label: t('Im lặng, để bên gọi hết giờ') },
              { value: 'cut', label: t('Trả nửa chừng rồi đứt') },
            ]}
            onChange={(end) => {
              const { end: _, ...others } = faults;
              onChange(end === '' ? others : { ...others, end });
            }}
          />
        </Field>
      </div>
      <label className={styles.wide}>
        <span className={styles.label}>{t('Chỉ áp cho các địa chỉ này, mỗi dòng một cái')}</span>
        <textarea
          ref={only}
          className={`${styles.area} mono`}
          rows={3}
          spellCheck={false}
          placeholder="POST /orders/*"
          value={faults.only.join('\n')}
          onChange={(event) =>
            onChange({ ...faults, only: event.target.value ? event.target.value.split('\n') : [] })
          }
        />
      </label>
    </div>
  );
}
