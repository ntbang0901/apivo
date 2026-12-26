import { Keyboard, Pencil, X } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useState } from 'react';
import { ResetMark } from '@/features/parts/ResetMark';
import { useFitsSearch, useIsSearching } from '@/features/parts/settingSearch';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { type Command, contributions } from '@/shell/registry';
import { assignedTo, ownerOf, pressedKeys, setShortcut } from '@/shell/shortcuts';
import { equal } from '@/state/equal';
import { changeSettings, useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Kbd } from '@/ui/Kbd';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { KEYBOARD_SETS, shortcutsIn } from '../keyboards';
import { FlagLine, Group, Line } from '../Line';
import lines from '../Line.module.css';
import styles from './pages.module.css';

export function ShortcutsPage() {
  const isSearching = useIsSearching();
  const [query, setQuery] = useState('');
  const [pressed, setPressed] = useState<string | null>(null);
  // Đổi phím là đổi cài đặt; đọc ở đây để cả danh sách được tính lại.
  useSettings(({ shortcuts }) => shortcuts);
  const commands = contributions('commands').filter((command) => {
    const keys = assignedTo(command) ?? '';
    return pressed ? keys === pressed : !query || score(query, command.title(), keys) > 0;
  });
  const findByKeys = async () => {
    const keys = await openDialog<string>((close) => <FindDialog close={close} />);
    if (keys) setPressed(keys);
  };
  return (
    <>
      <Group>
        <FlagLine
          of="shortcutsOn"
          hint={t('Tắt thì mọi lệnh chỉ còn chạy từ nút, menu và bảng lệnh.')}
        />
        <Line of="shortcuts" hint={t('Chọn bộ khác thì những phím bạn tự đổi được thay hết.')}>
          <KeyboardSetPicker />
        </Line>
      </Group>
      {!isSearching && (
        <div className={styles.head}>
          {pressed ? (
            <Button icon={X} onClick={() => setPressed(null)}>
              {t('Đang tìm phím')} <Kbd keys={pressed} />
            </Button>
          ) : (
            <SearchField label={t('Tìm theo tên lệnh')} value={query} onChange={setQuery} />
          )}
          <span />
          <Button icon={Keyboard} onClick={() => void findByKeys()}>
            {t('Tìm bằng cách bấm phím')}
          </Button>
        </div>
      )}
      {commands.length === 0 && (
        <EmptyState
          icon={Keyboard}
          title={pressed ? t('Chưa lệnh nào dùng phím này') : t('Không có lệnh nào khớp')}
        />
      )}
      <Group>
        {commands.map((command) => (
          <CommandLine key={command.id} command={command} />
        ))}
      </Group>
    </>
  );
}

function KeyboardSetPicker() {
  const own = useSettings(({ shortcuts }) => shortcuts);
  const current = KEYBOARD_SETS.find((set) => equal(shortcutsIn(set), own))?.id ?? '';
  const choose = (id: string) => {
    const set = KEYBOARD_SETS.find((one) => one.id === id);
    if (!set || id === current) return;
    changeSettings({ shortcuts: shortcutsIn(set) });
    toast(t('Đã đổi sang bộ phím “{name}”', { name: set.title() }), {
      kind: 'ok',
      action: { label: t('Hoàn tác'), run: () => changeSettings({ shortcuts: own }) },
    });
  };
  return (
    <Select
      label={t('Bộ phím')}
      value={current}
      options={[
        ...KEYBOARD_SETS.map(({ id, title }) => ({ value: id, label: title() })),
        ...(current ? [] : [{ value: '', label: t('Bạn tự sắp') }]),
      ]}
      onChange={choose}
    />
  );
}

function CommandLine({ command }: { command: Command }) {
  const title = command.title();
  const keys = assignedTo(command);
  const isOwn = useSettings(({ shortcuts }) => command.id in shortcuts);
  const twin = keys ? ownerOf(keys, command.id) : undefined;
  if (!useFitsSearch(title)) return null;
  const change = async () => {
    const next = await openDialog<string>((close) => (
      <RecordDialog command={command} close={close} />
    ));
    if (next !== undefined) setShortcut(command.id, next);
  };
  return (
    <div data-setting={title} className={`${lines.line} ${lines.short}`}>
      {isOwn && <ResetMark name={title} onReset={() => setShortcut(command.id, null)} />}
      <div className={lines.words}>
        {title}
        {twin && (
          <span className={styles.warning}>
            {t('Trùng phím với “{name}”.', { name: twin.title() })}
          </span>
        )}
      </div>
      <div className={styles.keys}>
        {keys ? <Kbd keys={keys} /> : <span className={styles.none}>{t('Không có')}</span>}
        <IconButton
          label={t('Đổi phím tắt của “{name}”', { name: title })}
          icon={Pencil}
          size="sm"
          onClick={() => void change()}
        />
      </div>
    </div>
  );
}

/** Phím một mình thì để gõ chữ, nên phải kèm phím phụ, trừ các phím F. */
const canUse = (keys: string) => /^(Mod|Ctrl|Alt)\+/.test(keys) || /^(Shift\+)?F\d+$/.test(keys);

function PressBox({ onPress, children }: { onPress: (keys: string) => void; children: ReactNode }) {
  const press = (event: KeyboardEvent) => {
    const { key } = event;
    // Tab để tới các nút, Esc để đóng, Enter để nhận: những phím này giữ việc của chúng.
    const isPlain = !event.metaKey && !event.ctrlKey && !event.altKey;
    if (['Tab', 'Escape', 'Enter'].includes(key) && isPlain) return;
    event.preventDefault();
    const pressed = pressedKeys(event.nativeEvent);
    if (pressed) onPress(pressed);
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: ô này nhận tổ hợp phím chứ không nhận chữ
    <div
      role="textbox"
      tabIndex={0}
      aria-label={t('Bấm tổ hợp phím')}
      data-first-focus
      className={styles.press}
      onKeyDown={press}
    >
      {children}
    </div>
  );
}

function FindDialog({ close }: { close: (keys?: string) => void }) {
  return (
    <Dialog
      title={t('Tìm bằng cách bấm phím')}
      description={t('Bấm thử một tổ hợp phím để biết lệnh nào đang dùng nó.')}
      onClose={() => close()}
    >
      <PressBox onPress={close}>{t('Bấm tổ hợp phím')}</PressBox>
    </Dialog>
  );
}

interface RecordProps {
  command: Command;
  close: (keys?: string) => void;
}

function RecordDialog({ command, close }: RecordProps) {
  const [keys, setKeys] = useState<string | null>(null);
  const owner = keys && ownerOf(keys, command.id);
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
      <PressBox onPress={setKeys}>{keys ? <Kbd keys={keys} /> : t('Bấm tổ hợp phím')}</PressBox>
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
