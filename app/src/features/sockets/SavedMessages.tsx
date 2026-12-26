import clsx from 'clsx';
import { Ellipsis, GripVertical, SendHorizontal } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { useReorder } from '@/editor/reorder';
import type { SavedMessage } from '@/engine/api';
import { payloadName } from '@/features/parts/payload/kinds';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { RenameInput } from '@/ui/RenameInput';
import { send } from './live';
import styles from './SavedMessages.module.css';
import { loadSaved, moveSaved, removeSaved, renameSaved, useLoadedMessage } from './saved';

interface Props {
  id: string;
  messages: SavedMessage[];
  /** Tin đang được đổi tên. */
  renaming: string | null;
  onRename: (message: string | null) => void;
}

/** Các tin đã đặt tên: nạp vào khung soạn, gửi ngay, đổi tên, kéo để xếp lại. */
export function SavedMessages({ id, messages, renaming, onRename }: Props) {
  const loaded = useLoadedMessage((all) => all[id]);
  const { dragging, handleProps, dropMark } = useReorder((from, to) => moveSaved(id, from, to));
  const [moved, setMoved] = useState<string | null>(null);

  const keys = (event: KeyboardEvent, index: number, one: SavedMessage) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step && event.altKey) {
      event.preventDefault();
      setMoved(one.id);
      moveSaved(id, index, index + step);
    } else if (event.key === 'F2') onRename(one.id);
    else if (event.key === 'Delete') removeSaved(id, one.id);
  };

  return (
    <section className={styles.saved} aria-label={t('Tin đã lưu')}>
      <h3 className={styles.title}>{t('Tin đã lưu')}</h3>
      {!messages.length && (
        <p className={styles.empty}>{t('Soạn một tin rồi bấm Lưu tin để dùng lại.')}</p>
      )}
      <ul className={styles.list} data-rows>
        {messages.map((one, index) => (
          <li
            key={one.id}
            data-row
            data-drop={dropMark(index)}
            className={clsx(
              styles.row,
              loaded === one.id && styles.loaded,
              dragging === index && styles.dragging,
            )}
          >
            <span className={styles.handle} aria-hidden {...handleProps(index)}>
              <GripVertical size={12} />
            </span>
            {renaming === one.id ? (
              <RenameInput
                name={one.name}
                onDone={(name) => {
                  if (name) renameSaved(id, one.id, name);
                  onRename(null);
                }}
              />
            ) : (
              <button
                type="button"
                // Xếp lại bằng phím thì React dời dòng đi, nên phải đưa con trỏ theo nó.
                ref={(button) => {
                  if (button && moved === one.id) {
                    button.focus();
                    setMoved(null);
                  }
                }}
                className={styles.name}
                aria-current={loaded === one.id}
                title={one.text.slice(0, 500)}
                onClick={() => loadSaved(id, one)}
                onDoubleClick={() => onRename(one.id)}
                onKeyDown={(event) => keys(event, index, one)}
              >
                <span className={styles.label}>{one.name}</span>
                <span className={styles.kind}>{payloadName(one.type)}</span>
              </button>
            )}
            <IconButton
              size="sm"
              icon={SendHorizontal}
              label={t('Gửi tin {name}', { name: one.name })}
              onClick={() => void send(id, { type: one.type, text: one.text })}
            />
            <Menu
              align="end"
              items={[
                { label: t('Đổi tên'), shortcut: 'F2', onSelect: () => onRename(one.id) },
                {
                  label: t('Chuyển lên'),
                  disabled: index === 0,
                  onSelect: () => moveSaved(id, index, index - 1),
                },
                {
                  label: t('Chuyển xuống'),
                  disabled: index === messages.length - 1,
                  onSelect: () => moveSaved(id, index, index + 1),
                },
                '-',
                {
                  label: t('Xóa tin'),
                  danger: true,
                  onSelect: () => removeSaved(id, one.id),
                },
              ]}
            >
              <IconButton
                size="sm"
                icon={Ellipsis}
                label={t('Việc khác với tin {name}', { name: one.name })}
              />
            </Menu>
          </li>
        ))}
      </ul>
    </section>
  );
}
