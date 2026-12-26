import clsx from 'clsx';
import { Tag, X } from 'lucide-react';
import { useRef, useState } from 'react';
import { useRevealMark } from '@/editor/place';
import { t } from '@/i18n';
import styles from './TagsField.module.css';

interface Props {
  tags: string[];
  onChange: (tags: string[]) => void;
  className?: string | undefined;
}

/** Nhãn tự đặt, để lọc trong cây. Enter hoặc dấu phẩy là thêm nhãn. */
export function TagsField({ tags, onChange, className }: Props) {
  const [text, setText] = useState('');
  const add = () => {
    const added = text
      .split(',')
      .map((tag) => tag.trim())
      .filter((tag) => tag && !tags.includes(tag));
    if (added.length) onChange([...tags, ...new Set(added)]);
    setText('');
  };
  return (
    <div className={clsx(styles.field, className)}>
      <Tag size={13} aria-hidden className={styles.icon} />
      {tags.map((tag, index) => (
        <Chip
          key={tag}
          tag={tag}
          place={`/tags/${index}`}
          onRemove={() => onChange(tags.filter((one) => one !== tag))}
        />
      ))}
      <input
        aria-label={t('Thêm nhãn')}
        placeholder={t('Thêm nhãn')}
        value={text}
        spellCheck={false}
        autoComplete="off"
        className={styles.input}
        onChange={(event) => setText(event.target.value)}
        onBlur={add}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === 'Enter' || event.key === ',') {
            event.preventDefault();
            add();
          } else if (event.key === 'Backspace' && !text && tags.length) {
            onChange(tags.slice(0, -1));
          }
        }}
      />
    </div>
  );
}

function Chip({ tag, place, onRemove }: { tag: string; place: string; onRemove: () => void }) {
  const box = useRef<HTMLSpanElement>(null);
  useRevealMark(place, box);
  return (
    <span ref={box} className={styles.tag}>
      {tag}
      <button type="button" aria-label={t('Bỏ nhãn {name}', { name: tag })} onClick={onRemove}>
        <X size={11} aria-hidden />
      </button>
    </span>
  );
}
