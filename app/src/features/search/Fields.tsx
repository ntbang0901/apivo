import { ChevronRight, ListFilter } from 'lucide-react';
import {
  type ComponentProps,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Tooltip } from '@/ui/Tooltip';
import styles from './Fields.module.css';
import { Filters, Within } from './Filters';
import { setNext, useSearch, usesMarks, want } from './state';

interface Props {
  problem: string | null;
  /** The selected row in the results list. */
  current: string | undefined;
  onKeyDown: (event: KeyboardEvent) => void;
}

/** Search box, replace box, options and filters. */
export function Fields({ problem, current, onKeyDown }: Props) {
  const { wanted, next, asked } = useSearch();
  const input = useRef<HTMLInputElement>(null);
  const filtered = wanted.places.length + wanted.methods.length + wanted.tags.length;
  const [filtering, setFiltering] = useState(filtered > 0);
  const replacing = next !== null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: each call is one more focus
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [asked]);

  return (
    <>
      <div className={styles.inputs}>
        <IconButton
          label={replacing ? t('Hide the replace field') : t('Show the replace field')}
          icon={ChevronRight}
          size="sm"
          aria-expanded={replacing}
          className={replacing ? styles.open : styles.closed}
          onMouseDown={keepFocus}
          onClick={() => {
            setNext(replacing ? null : '');
            if (replacing) input.current?.focus();
          }}
        />
        <div className={styles.lines}>
          <PlainField
            ref={input}
            label={t('Text to find')}
            value={wanted.text}
            onChange={(text) => want({ text })}
            error={problem}
            aria-controls="search-results"
            aria-activedescendant={current}
            onKeyDown={onKeyDown}
          />
          {replacing && (
            <PlainField
              autoFocus={wanted.text !== ''}
              label={t('Replace with')}
              value={next}
              onChange={setNext}
              hint={
                wanted.regex
                  ? t('$1 is the first group in brackets, $& is the whole match.')
                  : undefined
              }
            />
          )}
        </div>
      </div>
      <div className={styles.options}>
        <Option
          label={t('Match case')}
          on={wanted.exactCase}
          onClick={() => want({ exactCase: !wanted.exactCase })}
        >
          Aa
        </Option>
        <Option
          label={t('Match diacritics')}
          on={usesMarks(wanted)}
          onClick={() => want({ marks: !usesMarks(wanted) })}
        >
          {t('é')}
        </Option>
        <Option
          label={t('Whole word')}
          on={wanted.word}
          onClick={() => want({ word: !wanted.word })}
        >
          <u>ab</u>
        </Option>
        <Option
          label={t('Regular expression')}
          on={wanted.regex}
          onClick={() => want({ regex: !wanted.regex })}
        >
          .*
        </Option>
        <span className={styles.space} />
        <IconButton
          label={t('Filter where to search')}
          icon={ListFilter}
          size="sm"
          aria-expanded={filtering}
          active={filtering || filtered > 0}
          onClick={() => setFiltering(!filtering)}
        />
      </div>
      {filtering && <Filters />}
      <Within />
    </>
  );
}

/** Pressing a button beside the search box still lets you keep typing in it. */
const keepFocus = (event: MouseEvent) => event.preventDefault();

function PlainField(props: ComponentProps<typeof TextField>) {
  return <TextField size="sm" showLabel={false} placeholder={props.label} {...props} />;
}

function Option(props: { label: string; on: boolean; onClick: () => void; children: ReactNode }) {
  const { label, on, onClick, children } = props;
  return (
    <Tooltip content={label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={on}
        className={styles.option}
        onMouseDown={keepFocus}
        onClick={onClick}
      >
        {children}
      </button>
    </Tooltip>
  );
}
