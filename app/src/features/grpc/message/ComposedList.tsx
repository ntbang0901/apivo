import clsx from 'clsx';
import { GripVertical, Trash2 } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { useReorder } from '@/editor/reorder';
import type { GrpcMessage } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { IconButton } from '@/ui/Button';
import { RenameInput } from '@/ui/RenameInput';
import { undoable } from '../../parts/undo';
import { chooseMessage } from '../calls';
import styles from './Message.module.css';
import { messagesOf } from './sample';

/** Các tin đã soạn: chọn, đổi tên, kéo đổi thứ tự, xóa. */
export function ComposedList({ id, chosen }: { id: string; chosen: number }) {
  const messages = useDoc<'grpc'>(id)?.messages ?? [];
  const [renaming, setRenaming] = useState<number | null>(null);
  const list = useRef<HTMLUListElement>(null);
  const toFocus = useRef<number | null>(null);
  const put = (next: GrpcMessage[], at: number) => {
    editDoc<'grpc'>(id, { messages: next });
    chooseMessage(id, Math.max(0, Math.min(at, next.length - 1)));
  };
  // Dòng xếp theo vị trí, nên sau khi đổi chỗ hay xóa thì con trỏ phải được đặt lại đúng tin.
  useEffect(() => {
    const at = toFocus.current;
    toFocus.current = null;
    // Người dùng đã bấm sang chỗ khác thì không giành lại.
    if (at === null || (document.activeElement ?? document.body) !== document.body) return;
    list.current?.querySelectorAll<HTMLElement>('[data-name]')[at]?.focus();
  });
  const stay = (at: number) => {
    toFocus.current = at;
    (document.activeElement as HTMLElement | null)?.blur();
  };
  const move = (from: number, to: number) => {
    const next = [...messagesOf(id)];
    const [moved] = next.splice(from, 1);
    if (!moved || to < 0 || to > next.length) return;
    next.splice(to, 0, moved);
    put(next, to);
  };
  const remove = (index: number) => {
    const before = messagesOf(id);
    const removed = before[index];
    if (!removed) return;
    put(before.toSpliced(index, 1), index);
    // Chỉ đưa tin đã xóa về, vì các tin còn lại có thể đã được sửa thêm.
    undoable(t('Đã xóa tin'), () => put(messagesOf(id).toSpliced(index, 0, removed), index));
  };
  const { dragging, handleProps, dropMark } = useReorder(move);
  const onKeyDown = (event: KeyboardEvent, index: number) => {
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    const within = (at: number, count: number) => Math.max(0, Math.min(at, count - 1));
    if (step && event.altKey) {
      move(index, index + step);
      stay(within(index + step, messages.length));
    } else if (step) {
      const next = within(index + step, messages.length);
      chooseMessage(id, next);
      stay(next);
    } else if (event.key === 'F2') setRenaming(index);
    else if (event.key === 'Delete' || event.key === 'Backspace') {
      remove(index);
      stay(within(index, messages.length - 1));
    } else return;
    event.preventDefault();
  };
  return (
    <ul ref={list} className={styles.list} aria-label={t('Các tin đã soạn')} data-rows>
      {messages.map((message, index) => {
        const name = message.name || t('Tin {number}', { number: formatNumber(index + 1) });
        return (
          <li
            // Thứ tự là danh tính duy nhất của một tin trong file.
            key={index}
            data-row
            data-drop={dropMark(index)}
            className={clsx(
              styles.item,
              index === chosen && styles.chosen,
              dragging === index && styles.dragged,
            )}
          >
            <span className={styles.grip} {...handleProps(index)}>
              <GripVertical size={13} aria-hidden />
            </span>
            {renaming === index ? (
              <RenameInput
                name={name}
                onDone={(next) => {
                  setRenaming(null);
                  toFocus.current = index;
                  if (next === null) return;
                  const all = messagesOf(id);
                  put(
                    all.map((one, at) => (at === index ? { ...one, name: next } : one)),
                    index,
                  );
                }}
              />
            ) : (
              <button
                type="button"
                className={styles.name}
                data-name
                aria-current={index === chosen}
                title={t('{name}. F2 đổi tên, Alt cùng mũi tên để đổi chỗ, Delete để xóa.', {
                  name,
                })}
                onClick={(event) => {
                  // WebKit không tự đưa con trỏ vào nút vừa bấm, mà phím tắt của dòng nằm ở đó.
                  event.currentTarget.focus();
                  chooseMessage(id, index);
                }}
                onDoubleClick={() => setRenaming(index)}
                onKeyDown={(event) => onKeyDown(event, index)}
              >
                {name}
              </button>
            )}
            <IconButton
              label={t('Xóa {name}', { name })}
              icon={Trash2}
              size="sm"
              className={styles.remove}
              onClick={() => remove(index)}
            />
          </li>
        );
      })}
    </ul>
  );
}
