import {
  ClipboardPaste,
  Copy,
  Eraser,
  Plus,
  SquareTerminal,
  TextSelect,
  Trash2,
} from 'lucide-react';
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { ScratchOnly } from '@/shell/Scratch';
import { pressedKeys, useShortcut } from '@/shell/shortcuts';
import { useSession } from '@/state/session';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { ContextMenu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import { returnFocus } from './focus';
import { KEYS, PANEL_KEYS, SCREEN_KEYS } from './keys';
import type { FindStep, Screen } from './screen';
import { closeTerminal, openTerminals, useTerminals } from './sessions';
import { newTerminal } from './show';
import styles from './TerminalView.module.css';

/** Shell thật của người dùng, đứng sẵn ở thư mục workspace. */
export function TerminalView() {
  const isScratch = useSession((state) => state.workspace?.scratch);
  return isScratch ? <ScratchOnly /> : <Terminals />;
}

function Terminals() {
  const { sessions, active, problem } = useTerminals();
  const workspace = useSession((state) => state.workspace?.id);
  const session = sessions.find(({ id }) => id === active);
  const screen = session?.screen;
  const panel = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [isFound, setFound] = useState(true);

  // biome-ignore lint/correctness/useExhaustiveDependencies: sang workspace khác thì mở terminal của workspace đó
  useEffect(() => void openTerminals(), [workspace]);
  useLayoutEffect(() => {
    const box = panel.current;
    return () => {
      if (box?.contains(document.activeElement)) returnFocus();
    };
  }, []);

  const find = (text: string, step: FindStep) => {
    setQuery(text);
    setFound(screen?.find(text, step) ?? true);
  };
  const choose = (id: string) => {
    find('', 'latest');
    useTerminals.setState({ active: id });
    sessions.find((one) => one.id === id)?.screen.focus();
  };
  const paste = async () => {
    try {
      screen?.paste(await platform.paste());
      screen?.focus();
    } catch (error) {
      toastError(t('Could not read the clipboard'), error);
    }
  };
  const copy = () => {
    const text = screen?.selection();
    if (text) void copyText(text);
  };
  const clear = () => {
    screen?.clear();
    screen?.focus();
  };
  const actions = {
    [KEYS.find]: () => search.current?.select(),
    [KEYS.clear]: clear,
    // Trên macOS menu Sửa của hệ thống đã lo chép và dán.
    ...(KEYS.copy === 'Mod+C' ? {} : { [KEYS.copy]: copy }),
  };
  const onKeyDownCapture = (event: KeyboardEvent) => {
    const run = actions[pressedKeys(event.nativeEvent) ?? ''];
    if (!run || event.nativeEvent.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    run();
  };
  const onSearchKey = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Enter') find(query, event.shiftKey ? 'newer' : 'older');
    if (event.key !== 'Escape') return;
    find('', 'latest');
    screen?.focus();
  };

  return (
    <div
      ref={panel}
      className={styles.terminal}
      data-terminal
      data-own-keys={PANEL_KEYS}
      onKeyDownCapture={onKeyDownCapture}
    >
      <div className={styles.bar}>
        {session && sessions.length > 1 && (
          <div className={styles.tabs}>
            <Segmented
              label={t('Terminals')}
              value={session.id}
              options={sessions.map(({ id, name }) => ({ value: id, label: name }))}
              onChange={choose}
            />
          </div>
        )}
        <SearchField
          ref={search}
          label={t('Search the terminal')}
          value={query}
          onChange={(text) => find(text, 'latest')}
          onKeyDown={onSearchKey}
          className={styles.search}
        />
        <span role="status" className={styles.none}>
          {!isFound && t('No results')}
        </span>
        <IconButton
          label={t('Clear the screen')}
          shortcut={KEYS.clear}
          icon={Eraser}
          size="sm"
          disabled={!session}
          onClick={clear}
        />
        <IconButton
          label={t('New terminal')}
          shortcut={useShortcut('terminal.new')}
          icon={Plus}
          size="sm"
          onClick={() => void newTerminal()}
        />
        <IconButton
          label={t('Close this terminal')}
          icon={Trash2}
          size="sm"
          disabled={!session}
          onClick={() => session && void closeTerminal(session.id)}
        />
      </div>
      {problem && session && <Banner kind="error">{problem}</Banner>}
      {problem && !session && (
        <EmptyState
          icon={SquareTerminal}
          title={t('Could not open a terminal')}
          actions={<Button onClick={() => void newTerminal()}>{t('Try again')}</Button>}
        >
          {problem}
        </EmptyState>
      )}
      {screen && (
        <ContextMenu
          items={() => [
            {
              label: t('Copy'),
              icon: Copy,
              shortcut: KEYS.copy,
              disabled: !screen.selection(),
              onSelect: copy,
            },
            {
              label: t('Paste'),
              icon: ClipboardPaste,
              shortcut: KEYS.paste,
              onSelect: () => void paste(),
            },
            { label: t('Select all'), icon: TextSelect, onSelect: screen.selectAll },
            '-',
            {
              label: t('Clear the screen'),
              icon: Eraser,
              shortcut: KEYS.clear,
              onSelect: clear,
            },
          ]}
        >
          <ScreenBox key={session.id} screen={screen} />
        </ContextMenu>
      )}
    </div>
  );
}

function ScreenBox({ screen, ...rest }: { screen: Screen }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => (box.current ? screen.mount(box.current) : undefined), [screen]);
  return (
    <div {...rest} className={styles.screen} data-own-keys={SCREEN_KEYS}>
      <div ref={box} />
    </div>
  );
}
