import { Menu as Base } from '@base-ui/react/menu';
import { ChevronDown } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { MethodLabel } from '@/ui/Labels';
import type { MenuAction, MenuEntry } from '@/ui/Menu';
import styles from './MethodMenu.module.css';

const COMMON = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
const NONE: string[] = [];
const TOKEN = /^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/;

interface Props {
  method: string;
  onChange: (method: string) => void;
  /** Above the custom method input, read again each time it opens. */
  more?: () => MenuEntry[];
}

/** Common methods, custom ones, and an input for a new method right in the menu. */
export function MethodMenu({ method, onChange, more }: Props) {
  const [open, setOpen] = useState(false);
  return (
    <Base.Root open={open} onOpenChange={setOpen}>
      <Base.Trigger
        render={
          <button
            type="button"
            className={styles.trigger}
            data-method
            aria-label={t('Method: {method}', { method })}
          >
            <MethodLabel method={method} />
            <ChevronDown size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
          </button>
        }
      />
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={6} alignOffset={2} align="start">
          <Choices
            method={method}
            more={more}
            onPick={(name) => {
              setOpen(false);
              onChange(name);
            }}
          />
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

interface ChoicesProps {
  method: string;
  more: Props['more'];
  onPick: (method: string) => void;
}

function Choices({ method, more, onPick }: ChoicesProps) {
  const [own, setOwn] = useMemory<string[]>('methods', NONE, 'app');
  const popup = useRef<HTMLDivElement>(null);
  const known = [...COMMON, ...own, ...([...COMMON, ...own].includes(method) ? [] : [method])];
  const others = (more?.() ?? []).filter(
    (entry): entry is MenuAction => typeof entry === 'object' && !!entry && 'onSelect' in entry,
  );
  const items = () => [
    ...(popup.current?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? []),
  ];
  const toInput = (event: KeyboardEvent) => {
    if (event.key !== 'ArrowDown' || event.target !== items().at(-1)) return;
    event.preventDefault();
    event.stopPropagation();
    popup.current?.querySelector('input')?.focus();
  };
  const add = (typed: string) => {
    const name = typed.toUpperCase();
    if (!COMMON.includes(name) && !own.includes(name)) setOwn([...own, name]);
    onPick(name);
  };
  return (
    <Base.Popup ref={popup} className={styles.popup} onKeyDownCapture={toInput}>
      <Base.RadioGroup value={method} onValueChange={(name) => onPick(String(name))}>
        {known.map((name) => (
          <Base.RadioItem key={name} value={name} className={styles.item} closeOnClick>
            <MethodLabel method={name} />
          </Base.RadioItem>
        ))}
      </Base.RadioGroup>
      {others.length > 0 && <Base.Separator className={styles.separator} />}
      {others.map(({ label, onSelect }) => (
        <Base.Item key={label} className={styles.item} onClick={onSelect}>
          {label}
        </Base.Item>
      ))}
      <Base.Separator className={styles.separator} />
      <Other onAdd={add} onUp={() => items().at(-1)?.focus()} />
    </Base.Popup>
  );
}

function Other({ onAdd, onUp }: { onAdd: (name: string) => void; onUp: () => void }) {
  const [text, setText] = useState('');
  const [wrong, setWrong] = useState(false);
  const keyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    // The menu listens to letter keys to jump between items, while here letters are being typed.
    if (event.key === 'Escape' || event.key === 'Tab') return;
    event.stopPropagation();
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'ArrowUp') {
      event.preventDefault();
      onUp();
      return;
    }
    if (event.key !== 'Enter') return;
    event.preventDefault();
    const name = text.trim();
    if (!name) return;
    if (TOKEN.test(name)) onAdd(name);
    else setWrong(true);
  };
  return (
    <>
      <input
        className={styles.other}
        // Otherwise the cursor jumps in as soon as the menu opens, and arrows and letters no longer pick
        // methods.
        tabIndex={-1}
        aria-label={t('Another method')}
        aria-invalid={wrong || undefined}
        placeholder={t('Type another method')}
        value={text}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => {
          setText(event.target.value);
          setWrong(false);
        }}
        onKeyDown={keyDown}
      />
      {wrong && (
        <p role="alert" className={styles.wrong}>
          {t("The name has characters that aren't allowed")}
        </p>
      )}
    </>
  );
}
