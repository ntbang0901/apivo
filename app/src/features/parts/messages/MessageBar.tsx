import { Ellipsis, Save, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { MessageFilter, MessageSide } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { clearMessages } from './clear';
import { sideName } from './MessageRow';
import styles from './Messages.module.css';

const TYPING = 150;

/** What the user chooses to view. */
export interface Chosen {
  text: string;
  side: MessageSide | null;
  label: string | null;
}

interface Props {
  log: string;
  labels?: string[] | undefined;
  filter: MessageFilter;
  chosen: Chosen;
  onChoose: (chosen: Chosen) => void;
  /** The number of messages viewable. */
  found: number;
  more: MenuEntry[];
}

export function MessageBar({ log, labels, filter, chosen, onChoose, found, more }: Props) {
  const [typed, setTyped] = useState(chosen.text);
  useEffect(() => {
    if (typed.trim() === chosen.text) return;
    const timer = setTimeout(() => onChoose({ ...chosen, text: typed.trim() }), TYPING);
    return () => clearTimeout(timer);
  }, [typed, chosen, onChoose]);
  const isFiltered = Object.keys(filter).length > 0;

  const save = async () => {
    try {
      const name = 'tin-nhan.jsonl';
      const path = await platform.pickSavePath({ title: t('Save messages'), name });
      if (!path) return;
      await call('live.save', { log, filter, path });
      toast(t('Messages saved'), { kind: 'ok', description: path });
    } catch (error) {
      toastError(t("Couldn't save the messages"), error);
    }
  };

  return (
    <div className={styles.bar}>
      <SearchField
        label={t('Search messages')}
        value={typed}
        onChange={setTyped}
        className={styles.search}
      />
      <Select<MessageSide | null>
        size="sm"
        label={t('Direction')}
        value={chosen.side}
        options={[
          { value: null, label: t('Both directions') },
          ...(['received', 'sent', 'other'] as const).map((value) => ({
            value,
            label: sideName(value),
          })),
        ]}
        onChange={(side) => onChoose({ ...chosen, side })}
      />
      {!!labels?.length && (
        <Select<string | null>
          size="sm"
          label={t('Message label')}
          value={chosen.label}
          options={[
            { value: null, label: t('All labels') },
            ...labels.map((value) => ({ value, label: value })),
          ]}
          onChange={(label) => onChoose({ ...chosen, label })}
        />
      )}
      <span role="status" className={styles.count}>
        {isFiltered
          ? t('{count} matching', { count: formatNumber(found) })
          : t('{count} {count:message|messages}', { count: formatNumber(found) })}
      </span>
      <div className={styles.actions}>
        <IconButton
          label={t('Clear all messages')}
          icon={Trash2}
          size="sm"
          disabled={!found && !isFiltered}
          onClick={() => void clearMessages(log)}
        />
        <Menu
          align="end"
          items={[
            {
              label: isFiltered
                ? t('Save filtered messages to file…')
                : t('Save messages to file…'),
              icon: Save,
              disabled: !found,
              onSelect: () => void save(),
            },
            ...more,
          ]}
        >
          <IconButton label={t('More actions for the message list')} icon={Ellipsis} size="sm" />
        </Menu>
      </div>
    </div>
  );
}
