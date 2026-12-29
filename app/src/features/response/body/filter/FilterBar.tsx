import clsx from 'clsx';
import { History, X } from 'lucide-react';
import {
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from 'react';
import { replaceText } from '@/editor/replaceText';
import { SuggestionRow, Suggestions } from '@/editor/Suggestions';
import type { Suggestion } from '@/editor/suggest';
import { formatNumber, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Segmented } from '@/ui/Toggle';
import styles from '../bars.module.css';
import type { Expression } from '../state';
import type { BodyProblem } from '../useBody';
import type { Shape } from './shape';
import { type FilterLanguage, suggestionsFor } from './suggest';

/** Filters after this long without typing. */
const PAUSE = 250;

interface Props {
  isMarkup: boolean;
  /** A body small enough to filter while typing. */
  isLive: boolean;
  draft: string;
  language: FilterLanguage;
  /** The expression in effect. */
  filter: Expression | null;
  results: number | null;
  problem: BodyProblem | null;
  isLoading: boolean;
  recent: Expression[];
  loadShape: () => Promise<Shape>;
  input: RefObject<HTMLInputElement | null>;
  onDraft: (draft: string) => void;
  onLanguage: (language: FilterLanguage) => void;
  /** `isAsked` when the user asked to filter, not filtering as they type. */
  onApply: (expression: Expression, isAsked: boolean) => void;
  onClear: () => void;
  onClose: () => void;
}

export function FilterBar(props: Props) {
  const { isMarkup, draft, language, filter, results, problem, isLoading, recent, input } = props;
  const { isLive, loadShape, onDraft, onLanguage, onApply, onClear, onClose } = props;
  const list = useId();
  const [shape, setShape] = useState<Shape>({});
  const [caret, setCaret] = useState<number | null>(null);
  const [current, setCurrent] = useState(0);
  useEffect(() => {
    let stale = false;
    loadShape().then(
      (found) => !stale && setShape(found),
      // Without suggestions typing still works.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [loadShape]);

  const found = useMemo(
    () => (caret === null ? [] : suggestionsFor(draft, caret, language, shape)),
    [draft, caret, language, shape],
  );
  const open = found.length > 0;
  const pointed = Math.min(current, found.length - 1);
  const close = () => setCaret(null);
  const pick = ({ from, to, text }: Suggestion) => {
    // Setting the text before moving the cursor makes fast typists' characters land in the middle.
    if (input.current) replaceText(input.current, from, to, text);
    close();
  };
  // Errors are normal while half typed; only say so clearly when the user asked to filter.
  const [isAsked, setAsked] = useState(true);
  const isTyped = useRef(false);
  const apply = () => {
    close();
    isTyped.current = false;
    setAsked(true);
    if (draft.trim()) onApply({ language, text: draft.trim() }, true);
    else onClear();
  };
  const latest = useRef({ onApply, onClear });
  latest.current = { onApply, onClear };
  useEffect(() => {
    if (!isLive || !isTyped.current) return;
    const timer = setTimeout(() => {
      // The user just filtered or cleared, so the typing-driven run has nothing left to do.
      if (!isTyped.current) return;
      setAsked(false);
      if (draft.trim()) latest.current.onApply({ language, text: draft.trim() }, false);
      else latest.current.onClear();
    }, PAUSE);
    return () => clearTimeout(timer);
  }, [isLive, draft, language]);
  const clear = () => {
    close();
    isTyped.current = false;
    onDraft('');
    onClear();
  };
  const keyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const chosen = found[pointed];
    if (step && open) setCurrent((found.length + pointed + step) % found.length);
    else if (step) setCaret(event.currentTarget.selectionStart);
    else if (event.key === 'Tab' && chosen) pick(chosen);
    else if (event.key === 'Enter') apply();
    else if (event.key === 'Escape') {
      if (open) close();
      else if (draft) clear();
      else onClose();
    } else return;
    event.preventDefault();
  };

  const isApplied = filter?.text === draft.trim() && filter.language === language;
  return (
    <>
      <search className={styles.bar} aria-label={t('Filter the body')}>
        {!isMarkup && (
          <Segmented
            label={t('Filter language')}
            value={language}
            options={[
              { value: 'jsonpath', label: 'JSONPath' },
              { value: 'jq', label: 'jq' },
            ]}
            onChange={(next) => {
              // The same text read in the other language is a different expression, so filter again.
              isTyped.current = true;
              onLanguage(next);
            }}
          />
        )}
        <div className={clsx(styles.box, styles.wide, problem && styles.wrong)}>
          <input
            ref={input}
            className={styles.code}
            role="combobox"
            aria-label={isMarkup ? 'XPath' : t('Filter expression')}
            aria-expanded={open}
            aria-autocomplete="list"
            aria-controls={open ? list : undefined}
            aria-activedescendant={open ? `${list}-${pointed}` : undefined}
            aria-invalid={problem ? true : undefined}
            placeholder={EXAMPLES[language]}
            value={draft}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
            spellCheck={false}
            onChange={(event) => {
              setCurrent(0);
              setCaret(event.target.selectionStart);
              isTyped.current = true;
              onDraft(event.target.value);
            }}
            onKeyDown={keyDown}
            onBlur={close}
          />
          {recent.length > 0 && (
            <Menu
              align="end"
              items={recent.map((one) => ({
                label: one.text,
                hint: NAMES[one.language],
                onSelect: () => {
                  setAsked(true);
                  onApply(one, true);
                },
              }))}
            >
              <IconButton label={t('Recent expressions')} icon={History} size="sm" />
            </Menu>
          )}
        </div>
        <Button size="sm" busy={isLoading} disabled={isApplied && !problem} onClick={apply}>
          {t('Filter')}
        </Button>
        {filter && results !== null && (
          <span role="status" className={styles.status}>
            {t('{count} {count:result|results}', { count: formatNumber(results) })}
          </span>
        )}
        {problem && !isAsked && (
          <span role="status" className={clsx(styles.status, styles.error)} title={problem.message}>
            {t("Can't filter yet")}
          </span>
        )}
        {filter && (
          <Button size="sm" onClick={onClear}>
            {t('Clear filter')}
          </Button>
        )}
        <IconButton label={t('Close filter')} icon={X} size="sm" onClick={onClose} />
      </search>
      {problem && isAsked && <Fault text={filter?.text ?? draft} problem={problem} />}
      {open && (
        <Suggestions
          id={list}
          list={found.map((one) => ({
            key: one.label,
            content: <SuggestionRow {...one} />,
            run: () => pick(one),
          }))}
          current={pointed}
          wide={false}
          anchor={() => input.current?.getBoundingClientRect()}
          onPoint={setCurrent}
          onPick={({ run }) => run()}
        />
      )}
    </>
  );
}

const NAMES: Record<FilterLanguage, string> = { jsonpath: 'JSONPath', jq: 'jq', xpath: 'XPath' };

const EXAMPLES: Record<FilterLanguage, string> = {
  jsonpath: '$.items[?@.price > 10].name',
  jq: '.items[] | select(.price > 10) | .name',
  xpath: '//item[@id="1"]/name',
};

/** The expression with the error highlighted. */
function Fault({ text, problem: { message, at } }: { text: string; problem: BodyProblem }) {
  // The engine counts characters, while JavaScript strings count an emoji as two.
  const letters = [...text];
  return (
    <div role="alert" className={styles.fault}>
      <span>{message}</span>
      {at !== null && (
        <code>
          {letters.slice(0, at).join('')}
          <mark>{letters[at] ?? ' '}</mark>
          {letters.slice(at + 1).join('')}
        </code>
      )}
    </div>
  );
}
