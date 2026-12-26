import { ChevronRight, FlaskConical, MoreHorizontal, Save } from 'lucide-react';
import { useState } from 'react';
import { PlacedInput } from '@/editor/place';
import { t } from '@/i18n';
import { exampleMenu } from '@/shell/registry';
import { save } from '@/shell/saving';
import { useShortcut } from '@/shell/shortcuts';
import { useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { editExample, type OwnedExample } from '@/state/examples';
import { openExample, openItem } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { duplicateExamples, removeExamples } from '../parts/examples';
import { BaselineMark } from './BaselineMark';
import styles from './ExampleHead.module.css';
import { tryExample } from './work';

/** Request chứa ví dụ, tên sửa được tại chỗ, và những việc làm với ví dụ. */
export function ExampleHead({ owned: { request, example } }: { owned: OwnedExample }) {
  const open = useDocs(({ docs }) => docs[request]);
  const saveKeys = useShortcut('file.save');
  const { id, name, baseline } = example;
  if (!open) return null;
  const copy = async () => {
    const [made] = await duplicateExamples(request, [id]);
    if (made) openExample(made);
  };
  return (
    <header className={styles.head}>
      <nav aria-label={t('Nằm trong')} className={styles.path}>
        <button type="button" className={styles.owner} onClick={() => openItem(request)}>
          <ItemName name={shownName(open)} />
        </button>
        <ChevronRight size={12} aria-hidden />
        <Name value={name} onChange={(next) => editExample(id, { name: next })} />
        {baseline && <BaselineMark />}
      </nav>
      <Button size="sm" icon={FlaskConical} onClick={() => void tryExample(request, id)}>
        {t('Dùng thử')}
      </Button>
      <Button
        size="sm"
        icon={Save}
        disabled={!open.dirty && open.saved !== null}
        shortcut={saveKeys}
        onClick={() => void save(request)}
      >
        {t('Lưu')}
      </Button>
      <Menu
        align="end"
        items={() => [
          ...exampleMenu(request, [id], { hasTryButton: true }),
          '-',
          { label: t('Nhân bản'), onSelect: () => void copy() },
          { label: t('Xóa'), danger: true, onSelect: () => void removeExamples(request, [id]) },
        ]}
      >
        <IconButton label={t('Việc khác với ví dụ này')} icon={MoreHorizontal} size="sm" />
      </Menu>
    </header>
  );
}

function Name({ value, onChange }: { value: string; onChange: (name: string) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text?.trim() && text !== value) onChange(text.trim());
    setText(null);
  };
  return (
    <span className={styles.name} data-text={(text ?? value) || namedOr('')}>
      <PlacedInput
        place="/name"
        aria-label={t('Tên ví dụ')}
        value={text ?? value}
        placeholder={namedOr('')}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => setText(event.target.value)}
        onBlur={done}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === 'Enter') event.currentTarget.blur();
          if (event.key === 'Escape') setText(null);
        }}
      />
    </span>
  );
}
