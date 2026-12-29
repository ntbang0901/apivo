import {
  ArrowDown,
  ArrowUp,
  CaseSensitive,
  CaseUpper,
  ChevronRight,
  Regex,
  TextSelect,
  WholeWord,
  X,
} from 'lucide-react';
import {
  type KeyboardEvent,
  type PointerEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from 'react';
import { formatNumber, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { moveInRadios } from '@/ui/radios';
import styles from './FindPanel.module.css';
import { useKept, WIDTH } from './kept';
import type { Role } from './matches';

const NARROWEST = 320;
/** With the cursor in the search box these keys belong to it, not to app commands. */
const OWN_KEYS = 'Mod+Alt+C Mod+Alt+W Mod+Alt+R Mod+Alt+L Mod+F Mod+G Mod+Shift+G';
/** Only meaningful when replacing is possible. In read-only text they are still send and filter. */
const REPLACE_KEYS = 'Mod+Alt+F Mod+Enter';
const ROLES: [Role, () => string][] = [
  ['all', () => t('Everything')],
  ['keys', () => t('Keys')],
  ['values', () => t('Values')],
];

/** What the find box needs to know about the searched text, answered by whoever holds that text. */
export interface Finder {
  count: number;
  /** There are more than `count`. */
  more: boolean;
  /** The current match, -1 while on none. */
  current: number;
  /** Why searching failed: a short note beside the field and the full sentence below. */
  problem: { short: string; why: string } | null;
  zoned: boolean;
  replaced?: number | null;
  /** The query or the search options just changed. */
  seek: () => void;
  step: (way: 1 | -1) => void;
  /** `false` while no stretch is selected to limit the search to. */
  toggleZone: () => boolean;
  selectAll: () => void;
  close: () => void;
  /** Without it the text is read only. */
  replace?: { one: () => void; all: () => void; preview: () => void } | undefined;
}

interface Props {
  find: Finder;
  /** For JSON text, field names or values can be searched separately. */
  json: boolean;
  /** Width of the text pane below, so the box is not dragged wider than it. */
  room: () => number;
  /** The search region's name, when the screen has more than one kind. */
  label?: string | undefined;
  /** The input's name. */
  field?: string | undefined;
  input?: RefObject<HTMLInputElement | null> | undefined;
  /** Without `input` the field takes focus itself when it appears. */
  autoFocus?: boolean;
}

/** A floating find and replace box at the top right of a text pane. */
export function FindBox({ find, json, room, label, field, input: given, autoFocus }: Props) {
  const kept = useKept();
  const box = useRef<HTMLDivElement>(null);
  const own = useRef<HTMLInputElement>(null);
  const input = given ?? own;
  const replacement = useRef<HTMLInputElement>(null);
  const [zoneHint, setZoneHint] = useState(false);
  /** Position in the earlier searches being viewed, -1 is what is being typed. */
  const past = useRef(-1);
  const { count, current, problem, replace } = find;

  useEffect(() => {
    if (!autoFocus) return;
    input.current?.focus();
    input.current?.select();
  }, [autoFocus, input]);

  const { toReplace } = kept;
  const canReplace = Boolean(replace);
  useEffect(() => {
    if (!autoFocus || !toReplace) return;
    (canReplace ? replacement : input).current?.focus({ preventScroll: true });
    useKept.setState({ toReplace: false });
  }, [autoFocus, toReplace, canReplace, input]);

  const unfold = (open: boolean) => {
    useKept.setState({ open });
    requestAnimationFrame(() =>
      (open && replace ? replacement : input).current?.focus({ preventScroll: true }),
    );
  };
  const set = (change: Partial<ReturnType<typeof useKept.getState>>) => {
    useKept.setState(change);
    find.seek();
  };
  const limit = () => setZoneHint(!find.toggleZone());

  const status = () => {
    if (find.replaced != null) return t('Replaced {count}', { count: find.replaced });
    if (!kept.search) return '';
    if (problem) return problem.short;
    if (!count) return t('No results');
    const all = `${formatNumber(count)}${find.more ? '+' : ''}`;
    return current < 0 ? all : `${current + 1}/${all}`;
  };

  const recall = (way: 1 | -1) => {
    const { past: seen, search } = useKept.getState();
    if (!seen.length) return;
    const from = past.current < 0 && seen[0] === search ? 0 : past.current;
    past.current = Math.max(-1, Math.min(seen.length - 1, from + way));
    set({ search: past.current < 0 ? '' : (seen[past.current] ?? '') });
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const main = event.metaKey || event.ctrlKey;
    const inFind = event.target === input.current;
    const inReplace = event.target === replacement.current;
    const short: Record<string, () => void> = {
      KeyC: () => set({ caseSensitive: !kept.caseSensitive }),
      KeyW: () => set({ wholeWord: !kept.wholeWord }),
      KeyR: () => set({ regexp: !kept.regexp }),
      KeyL: limit,
      ...(replace && { KeyF: () => unfold(true) }),
    };
    const run = (): (() => void) | undefined => {
      if (event.key === 'Escape') return find.close;
      if (main && event.altKey) return short[event.code];
      if (main && event.code === 'KeyG') return () => find.step(event.shiftKey ? -1 : 1);
      if (main && event.code === 'KeyF') return () => input.current?.select();
      if (event.key === 'Enter' && inFind && event.altKey) return find.selectAll;
      if (event.key === 'Enter' && inFind && !main) {
        return () => find.step(event.shiftKey ? -1 : 1);
      }
      if (event.key === 'Enter' && inReplace) return main ? replace?.all : replace?.one;
      if (inFind && event.key === 'ArrowUp') return () => recall(1);
      if (inFind && event.key === 'ArrowDown') return () => recall(-1);
      return undefined;
    };
    const action = run();
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  };

  const size = (width: number) =>
    useKept.setState({ width: Math.max(NARROWEST, Math.min(width, room() - 90)) });
  const drag = (event: PointerEvent<HTMLElement>) => {
    const grip = event.currentTarget;
    const start = event.clientX;
    const was = box.current?.offsetWidth ?? kept.width;
    grip.setPointerCapture(event.pointerId);
    const move = (moved: globalThis.PointerEvent) => size(was + start - moved.clientX);
    grip.addEventListener('pointermove', move);
    grip.addEventListener(
      'lostpointercapture',
      () => grip.removeEventListener('pointermove', move),
      {
        once: true,
      },
    );
  };

  const toggles = [
    ['caseSensitive', CaseSensitive, t('Match case'), 'Alt+Mod+C'],
    ['wholeWord', WholeWord, t('Whole word'), 'Alt+Mod+W'],
    ['regexp', Regex, t('Regular expression'), 'Alt+Mod+R'],
  ] as const;
  const none = !count;
  return (
    // biome-ignore lint/a11y/useSemanticElements: `<search>` is not in WebKit on every macOS version
    <div
      ref={box}
      role="search"
      aria-label={label}
      data-own-keys={replace ? `${OWN_KEYS} ${REPLACE_KEYS}` : OWN_KEYS}
      className={styles.find}
      style={{ width: kept.width }}
      onKeyDown={keyDown}
      // WebKit does not focus a button when clicked; keeping focus in the input keeps Esc and Enter working.
      onMouseDown={(event) => {
        if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
      }}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: a draggable divider; `<hr>` cannot be dragged */}
      <div
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={t('Find box width')}
        aria-valuenow={Math.round(kept.width)}
        className={styles.grip}
        onPointerDown={drag}
        onDoubleClick={() => size(WIDTH)}
        onKeyDown={(event) => {
          const way = { ArrowLeft: 16, ArrowRight: -16 }[event.key];
          if (!way) return;
          event.preventDefault();
          event.stopPropagation();
          size((box.current?.offsetWidth ?? kept.width) + way);
        }}
      />
      <div className={styles.row}>
        <IconButton
          label={replace ? t('Show the replace field') : t('More find options')}
          icon={ChevronRight}
          size="sm"
          {...(replace && { shortcut: 'Alt+Mod+F' })}
          aria-expanded={kept.open}
          className={styles.more}
          onClick={() => unfold(!kept.open)}
        />
        <div className={styles.field} data-failed={(kept.search !== '' && none) || undefined}>
          <input
            ref={input}
            {...{ 'main-field': 'true' }}
            aria-label={field ?? t('Find')}
            aria-invalid={problem ? true : undefined}
            placeholder={label ?? t('Find')}
            value={kept.search}
            spellCheck={false}
            autoComplete="off"
            onChange={(event) => {
              past.current = -1;
              set({ search: event.target.value });
            }}
          />
          {json && kept.role !== 'all' && !kept.open && (
            <button
              type="button"
              className={styles.role}
              title={t('Everything')}
              onClick={() => set({ role: 'all' })}
            >
              {ROLES.find(([role]) => role === kept.role)?.[1]()}
            </button>
          )}
          <span role="status" className={styles.count}>
            {status()}
          </span>
          {toggles.map(([key, icon, label, shortcut]) => (
            <IconButton
              key={key}
              label={label}
              icon={icon}
              size="sm"
              shortcut={shortcut}
              active={kept[key]}
              onClick={() => set({ [key]: !kept[key] })}
            />
          ))}
        </div>
        <IconButton
          label={t('Previous match')}
          icon={ArrowUp}
          size="sm"
          shortcut="Shift+Enter"
          disabled={none}
          onClick={() => find.step(-1)}
        />
        <IconButton
          label={t('Next match')}
          icon={ArrowDown}
          size="sm"
          shortcut="Enter"
          disabled={none}
          onClick={() => find.step(1)}
        />
        <IconButton
          label={find.zoned ? t('Search the whole text') : t('Find in selection')}
          icon={TextSelect}
          size="sm"
          shortcut="Alt+Mod+L"
          active={find.zoned}
          onClick={limit}
        />
        <IconButton
          label={t('Close find')}
          icon={X}
          size="sm"
          shortcut="Escape"
          onClick={find.close}
        />
      </div>
      {problem && (
        <p role="alert" className={styles.hint}>
          {problem.why}
        </p>
      )}
      {zoneHint && !find.zoned && (
        <p role="alert" className={styles.hint}>
          {t('Select some text first')}
        </p>
      )}
      {kept.open && replace && (
        <div className={styles.row} data-indent>
          <div className={styles.field}>
            <input
              ref={replacement}
              aria-label={t('Replace with')}
              placeholder={t('Replace with')}
              value={kept.replace}
              spellCheck={false}
              autoComplete="off"
              onChange={(event) => {
                useKept.setState({ replace: event.target.value });
                replace.preview();
              }}
            />
            <IconButton
              label={t('Preserve case')}
              icon={CaseUpper}
              size="sm"
              active={kept.keepCase}
              onClick={() => useKept.setState({ keepCase: !kept.keepCase })}
            />
          </div>
          <Button size="sm" variant="ghost" disabled={none} onClick={replace.one}>
            {t('Replace')}
          </Button>
          <Button size="sm" variant="ghost" disabled={none} onClick={replace.all}>
            {t('Replace all')}
          </Button>
        </div>
      )}
      {kept.open && (
        <div className={styles.row} data-indent>
          {json && (
            <div
              role="radiogroup"
              aria-label={t('Look in')}
              className={styles.roles}
              onKeyDown={moveInRadios}
            >
              {ROLES.map(([role, label]) => (
                // biome-ignore lint/a11y/useSemanticElements: a segmented toggle
                <button
                  key={role}
                  type="button"
                  role="radio"
                  aria-checked={kept.role === role}
                  tabIndex={kept.role === role ? 0 : -1}
                  onClick={() => set({ role })}
                >
                  {label()}
                </button>
              ))}
            </div>
          )}
          <Button
            size="sm"
            variant="ghost"
            className={styles.every}
            disabled={none}
            onClick={find.selectAll}
          >
            {t('Select all')}
          </Button>
        </div>
      )}
    </div>
  );
}
