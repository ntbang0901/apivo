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
  // Changing a key changes settings; read it here so the whole list is recomputed.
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
          hint={t('When off, commands only run from buttons, menus and the command palette.')}
        />
        <Line of="shortcuts" hint={t('Choosing another one replaces every shortcut you changed.')}>
          <KeyboardSetPicker />
        </Line>
      </Group>
      {!isSearching && (
        <div className={styles.head}>
          {pressed ? (
            <Button icon={X} onClick={() => setPressed(null)}>
              {t('Looking for')} <Kbd keys={pressed} />
            </Button>
          ) : (
            <SearchField label={t('Search by command name')} value={query} onChange={setQuery} />
          )}
          <span />
          <Button icon={Keyboard} onClick={() => void findByKeys()}>
            {t('Find by pressing keys')}
          </Button>
        </div>
      )}
      {commands.length === 0 && (
        <EmptyState
          icon={Keyboard}
          title={pressed ? t('No command uses this shortcut') : t('No matching commands')}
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
    toast(t('Switched to the “{name}” keyboard layout', { name: set.title() }), {
      kind: 'ok',
      action: { label: t('Undo'), run: () => changeSettings({ shortcuts: own }) },
    });
  };
  return (
    <Select
      label={t('Keyboard layout')}
      value={current}
      options={[
        ...KEYBOARD_SETS.map(({ id, title }) => ({ value: id, label: title() })),
        ...(current ? [] : [{ value: '', label: t('Your own') }]),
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
            {t('Same shortcut as “{name}”.', { name: twin.title() })}
          </span>
        )}
      </div>
      <div className={styles.keys}>
        {keys ? <Kbd keys={keys} /> : <span className={styles.none}>{t('None')}</span>}
        <IconButton
          label={t('Change the shortcut for “{name}”', { name: title })}
          icon={Pencil}
          size="sm"
          onClick={() => void change()}
        />
      </div>
    </div>
  );
}

/** A lone key is for typing, so it needs a modifier, except F keys. */
const canUse = (keys: string) => /^(Mod|Ctrl|Alt)\+/.test(keys) || /^(Shift\+)?F\d+$/.test(keys);

function PressBox({ onPress, children }: { onPress: (keys: string) => void; children: ReactNode }) {
  const press = (event: KeyboardEvent) => {
    const { key } = event;
    // Tab reaches the buttons, Esc closes, Enter accepts: these keys keep their jobs.
    const isPlain = !event.metaKey && !event.ctrlKey && !event.altKey;
    if (['Tab', 'Escape', 'Enter'].includes(key) && isPlain) return;
    event.preventDefault();
    const pressed = pressedKeys(event.nativeEvent);
    if (pressed) onPress(pressed);
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: this field takes key combinations, not text
    <div
      role="textbox"
      tabIndex={0}
      aria-label={t('Press a key combination')}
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
      title={t('Find by pressing keys')}
      description={t('Press a key combination to see which command uses it.')}
      onClose={() => close()}
    >
      <PressBox onPress={close}>{t('Press a key combination')}</PressBox>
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
      title={t('Shortcut for “{name}”', { name: command.title() })}
      submitLabel={owner ? t('Reassign shortcut') : t('Use this shortcut')}
      submitDisabled={!usable}
      extra={<Button onClick={() => close('')}>{t('No shortcut')}</Button>}
      onClose={() => close()}
      onSubmit={() => keys && close(keys)}
    >
      <PressBox onPress={setKeys}>
        {keys ? <Kbd keys={keys} /> : t('Press a key combination')}
      </PressBox>
      {keys && !usable && (
        <p className={styles.warning}>{t('Include ⌘, Ctrl or Alt, or use an F key.')}</p>
      )}
      {owner && (
        <p className={styles.warning}>
          {t('“{name}” uses this shortcut and will lose it.', { name: owner.title() })}
        </p>
      )}
    </Dialog>
  );
}
