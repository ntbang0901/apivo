import { Keyboard, Pencil, RotateCcw } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { type Command, contributions } from '@/shell/registry';
import { ownerOf, pressedKeys, setShortcut, shortcutOf } from '@/shell/shortcuts';
import { changeSettings, useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Group, Line } from '../Line';
import styles from './pages.module.css';

export function ShortcutsPage() {
  const own = useSettings((settings) => settings.shortcuts);
  const [query, setQuery] = useState('');
  const commands = contributions('commands').filter(
    (command) => !query || score(query, command.title(), shortcutOf(command) ?? '') > 0,
  );
  return (
    <>
      <div className={styles.head}>
        <SearchField label={t('Tìm theo tên lệnh')} value={query} onChange={setQuery} />
        <span />
        <Button
          icon={RotateCcw}
          disabled={Object.keys(own).length === 0}
          onClick={() => changeSettings({ shortcuts: {} })}
        >
          {t('Đưa tất cả về mặc định')}
        </Button>
      </div>
      {commands.length === 0 && <EmptyState icon={Keyboard} title={t('Không có lệnh nào khớp')} />}
      <Group>
        {commands.map((command) => (
          <Line key={command.id} title={command.title()}>
            <Keys command={command} isOwn={command.id in own} />
          </Line>
        ))}
      </Group>
    </>
  );
}

function Keys({ command, isOwn }: { command: Command; isOwn: boolean }) {
  const keys = shortcutOf(command);
  const change = async () => {
    const next = await openDialog<string>((close) => (
      <RecordDialog command={command} close={close} />
    ));
    if (next !== undefined) setShortcut(command.id, next);
  };
  return (
    <div className={styles.keys}>
      {isOwn && (
        <IconButton
          label={t('Về phím mặc định')}
          icon={RotateCcw}
          size="sm"
          onClick={() => setShortcut(command.id, null)}
        />
      )}
      {keys ? <Kbd keys={keys} /> : <span className={styles.none}>{t('Không có')}</span>}
      <IconButton
        label={t('Đổi phím tắt của “{name}”', { name: command.title() })}
        icon={Pencil}
        size="sm"
        onClick={() => void change()}
      />
    </div>
  );
}

/** Phím một mình thì để gõ chữ, nên phải kèm phím phụ, trừ các phím F. */
const canUse = (keys: string) => /^(Mod|Ctrl|Alt)\+/.test(keys) || /^(Shift\+)?F\d+$/.test(keys);

interface RecordProps {
  command: Command;
  close: (keys?: string) => void;
}

function RecordDialog({ command, close }: RecordProps) {
  const [keys, setKeys] = useState<string | null>(null);
  const owner = keys && ownerOf(keys, command.id);
  const press = (event: KeyboardEvent) => {
    const { key } = event;
    // Tab để tới các nút, Esc để đóng, Enter để nhận: những phím này giữ việc của chúng.
    if (['Tab', 'Escape', 'Enter'].includes(key) && !event.metaKey && !event.ctrlKey) return;
    event.preventDefault();
    const pressed = pressedKeys(event.nativeEvent);
    if (pressed) setKeys(pressed);
  };
  const usable = keys !== null && canUse(keys);
  return (
    <Dialog
      title={t('Phím tắt cho “{name}”', { name: command.title() })}
      submitLabel={owner ? t('Lấy phím này') : t('Dùng phím này')}
      submitDisabled={!usable}
      extra={<Button onClick={() => close('')}>{t('Không dùng phím tắt')}</Button>}
      onClose={() => close()}
      onSubmit={() => keys && close(keys)}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: ô này nhận tổ hợp phím chứ không nhận chữ */}
      <div
        role="textbox"
        tabIndex={0}
        aria-label={t('Bấm tổ hợp phím')}
        data-first-focus
        className={styles.press}
        onKeyDown={press}
      >
        {keys ? <Kbd keys={keys} /> : t('Bấm tổ hợp phím')}
      </div>
      {keys && !usable && (
        <p className={styles.warning}>{t('Phải kèm ⌘, Ctrl hoặc Alt, hay dùng một phím F.')}</p>
      )}
      {owner && (
        <p className={styles.warning}>
          {t('“{name}” đang dùng phím này và sẽ mất nó.', { name: owner.title() })}
        </p>
      )}
    </Dialog>
  );
}
