import { Dialog as Base } from '@base-ui/react/dialog';
import { Search } from 'lucide-react';
import {
  type ClipboardEvent,
  type KeyboardEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { openDoc } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { openItem } from '@/state/tabs';
import { openDialog } from '@/ui/dialogs';
import { dismissing } from '@/ui/dismiss';
import { toastError } from '@/ui/toast';
import styles from './CommandPalette.module.css';
import { allEntries, commandEntries, type Entry, environmentEntries } from './palette/entries';
import { Foot } from './palette/Foot';
import { find, type Prefix, split } from './palette/find';
import { List, layOut, type Way } from './palette/List';
import { noteUse, recentKeys } from './palette/recent';
import { fallbackEntries, useTyped } from './palette/typed';

const wayOfKey = ({ metaKey, ctrlKey, altKey }: KeyboardEvent): Way => {
  if (metaKey || ctrlKey) return 'send';
  return altKey ? 'beside' : 'open';
};

/** `initial` can be a narrowing character like `>`, see `PREFIXES`. */
export async function openPalette(initial = ''): Promise<void> {
  await openDialog((close) => <CommandPalette initial={initial} close={close} />);
}

async function follow(entry: Entry, way: Way): Promise<void> {
  const { item, kind, key, run, sends } = entry;
  if (kind !== 'typed') noteUse(key);
  if (item && way === 'beside') openItem(item, { beside: true });
  else if (item && way === 'send' && sends) {
    openItem(item);
    await openDoc(item);
    await sendRequest(item).catch((error) => toastError(t("Couldn't send"), error));
  } else await run?.();
}

/** A one-line input swallows line breaks, so keep the pasted command's original separately. */
interface Pasted {
  shown: string;
  text: string;
}

function CommandPalette({ initial, close }: { initial: string; close: () => void }) {
  const [query, setQuery] = useState(initial);
  const [pasted, setPasted] = useState<Pasted | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const { prefix, text } = split(query);
  const typed = useTyped(prefix ? '' : pasted?.shown === query ? pasted.text : text);
  const recent = useMemo(recentKeys, []);
  const pool = useMemo(() => poolFor(prefix), [prefix]);
  const { rows, entries } = useMemo(() => {
    const first = typed.filter((entry) => entry.first);
    const last = typed.filter((entry) => !entry.first);
    const rest =
      text && prefix !== '>' && prefix !== '@'
        ? fallbackEntries(prefix === '#' ? text : query.trim())
        : [];
    return layOut([
      { title: null, entries: first },
      ...find(query, pool, recent),
      { title: null, entries: [...last, ...rest] },
    ]);
  }, [query, prefix, text, pool, recent, typed]);
  const current = Math.max(
    0,
    entries.findIndex(({ key }) => key === chosen),
  );
  const entry = entries[current];
  // Only previews once the user typed or pointed at a row: merely opening the palette changes nothing.
  const preview = text || chosen ? entry?.preview : undefined;
  useEffect(() => preview?.(), [preview]);
  // The search box takes focus before Base UI records the old place, so remember where to return ourselves.
  const [before] = useState(() => {
    const { activeElement, body } = document;
    // Returning `body` makes Base UI focus the first button of the whole page.
    return activeElement === body ? null : activeElement;
  });

  const change = (next: string) => {
    setQuery(next);
    setChosen(null);
  };
  const choose = (entry: Entry | undefined, way: Way) => {
    if (!entry?.run) return;
    // While previewing, apply for real before closing, or the old one flashes in between.
    if (entry.preview) {
      void follow(entry, way);
      close();
      return;
    }
    close();
    // A command may open another dialog, so wait for this one to close.
    setTimeout(() => void follow(entry, way));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 }[event.key];
    if (step && entries.length) {
      event.preventDefault();
      const to =
        Math.abs(step) === 1
          ? (entries.length + current + step) % entries.length
          : Math.max(0, Math.min(entries.length - 1, current + step));
      setChosen(entries[to]?.key ?? null);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      choose(entry, wayOfKey(event));
    }
  };
  const onPaste = (event: ClipboardEvent<HTMLInputElement>) => {
    const text = event.clipboardData.getData('text').trim();
    const { selectionStart, selectionEnd, value } = event.currentTarget;
    const isWhole = selectionStart === 0 && selectionEnd === value.length;
    if (!text.includes('\n') || !isWhole) return;
    event.preventDefault();
    const shown = text.replace(/\s*\\?\r?\n\s*/g, ' ');
    setPasted({ shown, text });
    change(shown);
  };

  return (
    <Base.Root open onOpenChange={dismissing(close)}>
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup
          className={styles.popup}
          aria-label={t('Quick search')}
          initialFocus={input}
          finalFocus={() => (before instanceof HTMLElement && before.isConnected ? before : false)}
        >
          <div className={styles.search}>
            <Search size={16} aria-hidden />
            {/* Takes focus as soon as it appears, since many type right after the opening key. */}
            <input
              ref={input}
              // biome-ignore lint/a11y/noAutofocus: text typed right after the shortcut must land here, not in the tree behind
              autoFocus
              role="combobox"
              aria-expanded
              aria-controls="palette"
              aria-activedescendant={entry ? `palette-${current}` : undefined}
              aria-label={t('Search requests, environments, commands, settings')}
              placeholder={t('Search requests, environments, commands, settings')}
              value={query}
              autoComplete="off"
              autoCorrect="off"
              spellCheck={false}
              onChange={(event) => change(event.target.value)}
              onPaste={onPaste}
              onKeyDown={onKeyDown}
            />
          </div>
          <List
            rows={rows}
            current={current}
            onPoint={(entry) => setChosen(entry.key)}
            onChoose={choose}
          />
          {!entries.length && <p className={styles.none}>{t('Nothing matches')}</p>}
          <Foot
            entry={entry}
            prefix={prefix}
            onPrefix={(prefix) => {
              change(prefix);
              input.current?.focus();
            }}
          />
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}

function poolFor(prefix: Prefix | null): Entry[] {
  if (prefix === '>') return commandEntries();
  return prefix === '@' ? environmentEntries() : allEntries();
}
