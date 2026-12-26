import clsx from 'clsx';
import { History, X } from 'lucide-react';
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from 'react';
import { Suggestions } from '@/editor/Suggestions';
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

interface Props {
  isMarkup: boolean;
  draft: string;
  language: FilterLanguage;
  /** Biểu thức đang áp dụng. */
  filter: Expression | null;
  results: number | null;
  problem: BodyProblem | null;
  isLoading: boolean;
  recent: Expression[];
  loadShape: () => Promise<Shape>;
  /** Đổi giá trị là nhận con trỏ. */
  calls: number;
  onDraft: (draft: string) => void;
  onLanguage: (language: FilterLanguage) => void;
  onApply: (expression: Expression) => void;
  onClear: () => void;
  onClose: () => void;
}

export function FilterBar(props: Props) {
  const { isMarkup, draft, language, filter, results, problem, isLoading, recent, calls } = props;
  const { loadShape, onDraft, onLanguage, onApply, onClear, onClose } = props;
  const input = useRef<HTMLInputElement>(null);
  const list = useId();
  const [shape, setShape] = useState<Shape>({});
  const [caret, setCaret] = useState<number | null>(null);
  const [current, setCurrent] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `calls` đổi là người dùng vừa gọi ô này
  useEffect(() => input.current?.select(), [calls]);
  useEffect(() => {
    let stale = false;
    loadShape().then(
      (found) => !stale && setShape(found),
      // Không có gợi ý thì vẫn gõ được.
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
    onDraft(draft.slice(0, from) + text + draft.slice(to));
    close();
    requestAnimationFrame(() => {
      input.current?.focus();
      input.current?.setSelectionRange(from + text.length, from + text.length);
    });
  };
  const apply = () => {
    close();
    if (draft.trim()) onApply({ language, text: draft.trim() });
    else onClear();
  };
  const keyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const chosen = found[pointed];
    if (step && open) setCurrent((found.length + pointed + step) % found.length);
    else if (step) setCaret(event.currentTarget.selectionStart);
    else if (event.key === 'Tab' && chosen) pick(chosen);
    else if (event.key === 'Enter') apply();
    else if (event.key === 'Escape') open ? close() : onClose();
    else return;
    event.preventDefault();
  };

  const isApplied = filter !== null && filter.text === draft.trim();
  return (
    <>
      <search className={styles.bar} aria-label={t('Lọc body')}>
        {!isMarkup && (
          <Segmented
            label={t('Ngôn ngữ lọc')}
            value={language}
            options={[
              { value: 'jsonpath', label: 'JSONPath' },
              { value: 'jq', label: 'jq' },
            ]}
            onChange={onLanguage}
          />
        )}
        <div className={clsx(styles.box, styles.wide, problem && styles.wrong)}>
          <input
            ref={input}
            className={styles.code}
            role="combobox"
            aria-label={isMarkup ? 'XPath' : t('Biểu thức lọc')}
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
                onSelect: () => onApply(one),
              }))}
            >
              <IconButton label={t('Biểu thức vừa dùng')} icon={History} size="sm" />
            </Menu>
          )}
        </div>
        <Button size="sm" busy={isLoading} disabled={isApplied && !problem} onClick={apply}>
          {t('Lọc')}
        </Button>
        {filter && results !== null && (
          <span role="status" className={styles.status}>
            {t('{count} kết quả', { count: formatNumber(results) })}
          </span>
        )}
        {filter && (
          <Button size="sm" onClick={onClear}>
            {t('Bỏ lọc')}
          </Button>
        )}
        <IconButton label={t('Đóng ô lọc')} icon={X} size="sm" onClick={onClose} />
      </search>
      {problem && <Fault text={filter?.text ?? draft} problem={problem} />}
      {open && (
        <Suggestions
          id={list}
          list={found}
          current={pointed}
          anchor={() => input.current?.getBoundingClientRect()}
          onPoint={setCurrent}
          onPick={pick}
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

/** Biểu thức kèm chỗ sai được tô lên. */
function Fault({ text, problem: { message, at } }: { text: string; problem: BodyProblem }) {
  // Phần ruột đếm theo ký tự, còn chuỗi của JavaScript tính emoji là hai.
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
