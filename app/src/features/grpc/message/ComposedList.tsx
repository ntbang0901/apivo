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
import { chooseMessage, rearranged } from '../sending';
import styles from './Message.module.css';
import { messagesOf, setMessage } from './sample';

/** Composed messages: select, rename, drag to reorder, delete. */
export function ComposedList({ id, chosen }: { id: string; chosen: number }) {
  const messages = useDoc<'grpc'>(id)?.messages ?? [];
  const [renaming, setRenaming] = useState<number | null>(null);
  const list = useRef<HTMLUListElement>(null);
  const toFocus = useRef<number | null>(null);
  const put = (next: GrpcMessage[], at: number) => {
    editDoc<'grpc'>(id, { messages: next });
    rearranged(id);
    chooseMessage(id, Math.max(0, Math.min(at, next.length - 1)));
  };
  // Rows are keyed by position, so after a move or delete focus has to be put back on the right message.
  useEffect(() => {
    const at = toFocus.current;
    toFocus.current = null;
    // If the user clicked elsewhere, do not take focus back.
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
    // Only brings back the deleted message, since the others may have been edited.
    undoable(t('Message deleted'), () => put(messagesOf(id).toSpliced(index, 0, removed), index));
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
    <ul ref={list} className={styles.list} aria-label={t('Composed messages')} data-rows>
      {messages.map((message, index) => {
        const name = message.name || t('Message {number}', { number: formatNumber(index + 1) });
        return (
          <li
            // Position is a message's only identity in the file.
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
                  setMessage(id, index, { name: next });
                  chooseMessage(id, index);
                }}
              />
            ) : (
              <button
                type="button"
                className={styles.name}
                data-name
                aria-current={index === chosen}
                title={t('{name}. F2 to rename, Alt with arrows to move, Delete to remove.', {
                  name,
                })}
                onClick={(event) => {
                  // WebKit does not focus a clicked button, while the row's shortcuts live there.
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
              label={t('Delete {name}', { name })}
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
