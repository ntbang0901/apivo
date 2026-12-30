import { History as Past, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { IconButton } from '@/ui/Button';
import { Popover } from '@/ui/Popover';
import { RenameInput } from '@/ui/RenameInput';
import { Spinner } from '@/ui/Spinner';
import styles from './chat.module.css';
import { readList, remove, rename, show, useChat } from './store';

export function History({ agentName }: { agentName: (id: string) => string }) {
  const chats = useChat((state) => state.chats);
  const open = useChat((state) => state.open);
  const [isOpen, setOpen] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);

  return (
    <Popover
      title={t('History')}
      open={isOpen}
      onOpenChange={(next) => {
        setOpen(next);
        setRenaming(null);
        if (next) void readList();
      }}
      trigger={<IconButton label={t('History')} icon={Past} size="sm" />}
    >
      {chats.length === 0 ? (
        <p className={styles.note}>{t('No conversations yet')}</p>
      ) : (
        <ul className={styles.history}>
          {chats.map((one) => (
            <li key={one.id} data-current={one.id === open || undefined}>
              {renaming === one.id ? (
                <RenameInput
                  name={one.title}
                  onDone={(name) => {
                    setRenaming(null);
                    if (name) void rename(one.id, name);
                  }}
                />
              ) : (
                <>
                  <button
                    type="button"
                    aria-current={one.id === open || undefined}
                    onClick={() => {
                      show(one.id);
                      setOpen(false);
                    }}
                  >
                    <span title={one.title}>{one.title || t('New chat')}</span>
                    <small>
                      {agentName(one.agent)} · {formatAgo(one.updatedAt)}
                    </small>
                  </button>
                  {one.running && (
                    <span role="img" aria-label={t('Working…')}>
                      <Spinner size={13} />
                    </span>
                  )}
                  <IconButton
                    label={t('Rename {name}', { name: one.title })}
                    tooltip={t('Rename')}
                    icon={Pencil}
                    size="sm"
                    onClick={() => setRenaming(one.id)}
                  />
                  <IconButton
                    label={t('Delete {name}', { name: one.title })}
                    tooltip={t('Delete§tool')}
                    icon={Trash2}
                    size="sm"
                    onClick={() => void remove(one)}
                  />
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </Popover>
  );
}
