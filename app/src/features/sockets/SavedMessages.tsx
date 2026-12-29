import clsx from 'clsx';
import { Ellipsis, GripVertical, SendHorizontal } from 'lucide-react';
import { type ComponentProps, type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { flash, useReveal } from '@/editor/place';
import { useReorder } from '@/editor/reorder';
import type { SavedMessage } from '@/engine/api';
import { payloadName } from '@/features/parts/payload/kinds';
import { t } from '@/i18n';
import type { Target } from '@/state/reveal';
import { IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { RenameInput } from '@/ui/RenameInput';
import { send } from './live';
import styles from './SavedMessages.module.css';
import {
  loadSaved,
  moveSaved,
  removeSaved,
  rename,
  renameSaved,
  useLoadedMessage,
  useRenaming,
} from './saved';

interface Props {
  id: string;
  messages: SavedMessage[];
}

interface NameProps extends ComponentProps<'button'> {
  index: number;
  isMoved: boolean;
  onFollowed: () => void;
}

/** The name of a saved message, focused when just reordered or when a search result opens it. */
function NameButton({ index, isMoved, onFollowed, ...rest }: NameProps) {
  const button = useRef<HTMLButtonElement>(null);
  const show = ({ focus }: Target) => {
    if (focus) button.current?.focus();
    button.current?.scrollIntoView({ block: 'nearest' });
    if (button.current) flash(button.current);
  };
  useReveal(`/messages/${index}/name`, show);
  useReveal(`/messages/${index}/text`, show);
  useEffect(() => {
    // Reordering by key moves the row in React, so focus has to follow.
    if (!isMoved) return;
    button.current?.focus();
    onFollowed();
  });
  return <button ref={button} type="button" className={styles.name} {...rest} />;
}

/** Named messages: load into the editor, send at once, rename, drag to reorder. */
export function SavedMessages({ id, messages }: Props) {
  const renaming = useRenaming((state) => state.message);
  const loaded = useLoadedMessage((all) => all[id]);
  const { dragging, handleProps, dropMark } = useReorder((from, to) => moveSaved(id, from, to));
  const [moved, setMoved] = useState<string | null>(null);

  const keys = (event: KeyboardEvent, index: number, one: SavedMessage) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step && event.altKey) {
      event.preventDefault();
      setMoved(one.id);
      moveSaved(id, index, index + step);
    } else if (event.key === 'F2') rename(one.id);
    else if (event.key === 'Delete') removeSaved(id, one.id);
  };

  return (
    <section className={styles.saved} aria-label={t('Saved messages')}>
      <h3 className={styles.title}>{t('Saved messages')}</h3>
      {!messages.length && (
        <p className={styles.empty}>{t('Write a message, then press Save message to reuse it.')}</p>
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
                  rename(null);
                }}
              />
            ) : (
              <NameButton
                index={index}
                isMoved={moved === one.id}
                onFollowed={() => setMoved(null)}
                aria-current={loaded === one.id}
                title={one.text.slice(0, 500)}
                onClick={() => loadSaved(id, one)}
                onDoubleClick={() => rename(one.id)}
                onKeyDown={(event) => keys(event, index, one)}
              >
                <span className={styles.label}>
                  <ItemName name={one.name} />
                </span>
                <span className={styles.kind}>{payloadName(one.type)}</span>
              </NameButton>
            )}
            <IconButton
              size="sm"
              icon={SendHorizontal}
              label={t('Send message {name}', { name: namedOr(one.name) })}
              onClick={() => void send(id, { type: one.type, text: one.text })}
            />
            <Menu
              align="end"
              items={[
                { label: t('Rename'), shortcut: 'F2', onSelect: () => rename(one.id) },
                {
                  label: t('Move up'),
                  disabled: index === 0,
                  onSelect: () => moveSaved(id, index, index - 1),
                },
                {
                  label: t('Move down'),
                  disabled: index === messages.length - 1,
                  onSelect: () => moveSaved(id, index, index + 1),
                },
                '-',
                {
                  label: t('Delete message'),
                  danger: true,
                  onSelect: () => removeSaved(id, one.id),
                },
              ]}
            >
              <IconButton
                size="sm"
                icon={Ellipsis}
                label={t('More actions for message {name}', { name: namedOr(one.name) })}
              />
            </Menu>
          </li>
        ))}
      </ul>
    </section>
  );
}
