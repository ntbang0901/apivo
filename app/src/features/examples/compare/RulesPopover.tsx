import { SlidersHorizontal, X } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import type { CompareRules } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Popover } from '@/ui/Popover';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './compare.module.css';
import { type RulesChange, withIgnored, withoutIgnored } from './rules';

interface Props {
  rules: CompareRules;
  /** Tên của ví dụ giữ cách so này. `null` khi không bên nào là ví dụ. */
  holder: string | null;
  /** Những dòng bỏ qua không hiểu được. */
  unread: string[];
  onChange: (change: RulesChange) => void;
}

/** Cách so: chỗ nào bỏ qua, và thứ tự có tính hay không. */
export function RulesPopover({ rules, holder, unread, onChange }: Props) {
  const count = rules.ignored.length;
  return (
    <Popover
      title={t('Cách so')}
      trigger={
        <Button size="sm" variant="ghost" icon={SlidersHorizontal}>
          {count ? t('Cách so, bỏ qua {count}', { count }) : t('Cách so')}
        </Button>
      }
    >
      <div className={styles.rules}>
        <Checkbox
          label={t('Mảng đổi thứ tự vẫn là giống nhau')}
          checked={rules.anyOrder}
          onChange={(anyOrder) => onChange((now) => ({ ...now, anyOrder }))}
        />
        <Checkbox
          label={t('Khóa đổi thứ tự cũng là khác nhau')}
          checked={rules.keyOrder}
          onChange={(keyOrder) => onChange((now) => ({ ...now, keyOrder }))}
        />
        <Key value={rules.key} onChange={(key) => onChange((now) => ({ ...now, key }))} />
        <Ignored rules={rules} unread={unread} onChange={onChange} />
        <p className={styles.note}>
          {holder
            ? t('Nằm cùng ví dụ “{name}” trong file, nên ai mở workspace này cũng so như vậy.', {
                name: holder,
              })
            : t('Chỉ dùng cho khung so này. So với một ví dụ thì cách so được lưu cùng ví dụ đó.')}
        </p>
      </div>
    </Popover>
  );
}

function Key({ value, onChange }: { value: string; onChange: (key: string) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text !== null && text.trim() !== value) onChange(text.trim());
    setText(null);
  };
  return (
    <TextField
      label={t('Ghép phần tử của mảng theo trường')}
      hint={t('Chẳng hạn id. Để trống thì ghép theo độ giống nhau.')}
      size="sm"
      mono
      value={text ?? value}
      onChange={setText}
      onBlur={done}
      onKeyDown={(event) => {
        if (event.key === 'Enter' && !event.nativeEvent.isComposing) done();
      }}
    />
  );
}

function Ignored({ rules, unread, onChange }: Omit<Props, 'holder'>) {
  const [text, setText] = useState('');
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!text.trim()) return;
    onChange((now) => withIgnored(now, text.trim()));
    setText('');
  };
  return (
    <section aria-label={t('Những chỗ bỏ qua')} className={styles.ignored}>
      <h4>{t('Những chỗ bỏ qua')}</h4>
      <ul>
        {rules.ignored.map((place) => (
          <li key={place}>
            <code title={place}>{place}</code>
            {unread.includes(place) && <em>{t('không hiểu được')}</em>}
            <IconButton
              label={t('Thôi bỏ qua {place}', { place })}
              icon={X}
              size="sm"
              onClick={() => onChange((now) => withoutIgnored(now, place))}
            />
          </li>
        ))}
      </ul>
      <form className={styles.add} onSubmit={add}>
        <TextField
          label={t('Thêm một chỗ bỏ qua')}
          showLabel={false}
          size="sm"
          mono
          placeholder="$.items[*].id"
          value={text}
          onChange={setText}
        />
        <Button size="sm" type="submit" disabled={!text.trim()}>
          {t('Thêm')}
        </Button>
      </form>
    </section>
  );
}
