import clsx from 'clsx';
import { Check, CircleSlash, MoreHorizontal, Trash2, X } from 'lucide-react';
import { memo } from 'react';
import { VariableField } from '@/editor/VariableField';
import type { CheckDoc, TestView, VisibleVariable } from '@/engine/api';
import { fromEngine, sentence, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import styles from './Checks.module.css';
import {
  isForeign,
  isSubject,
  needsPath,
  needsValue,
  opOptions,
  subjectOptions,
  typeOptions,
  valueText,
  withOp,
  withSubject,
} from './options';

/** Actions on a row, by position. Stable across renders, so typing in one row redraws only that row. */
export interface RowActions {
  change: (index: number, row: CheckDoc) => void;
  /** Adds a row of the same kind right below. */
  add: (index: number) => void;
  remove: (index: number) => void;
  menu: (index: number) => MenuEntry[];
}

export interface RowProps {
  row: CheckDoc;
  index: number;
  /** The test name this row produces, empty until read. */
  title: string;
  /** Why this row cannot run yet. */
  problem: string | null;
  result: TestView | undefined;
  /** A script error stopped the last send before this row. */
  isMissed: boolean;
  variables: VisibleVariable[];
  /** A header name, JSON path… that exists in the latest response. */
  offered: (check: string) => readonly string[];
  /** Names of saved examples; `null` for folders and collections, which have no example to compare. */
  examples: readonly string[] | null;
  /** Status code of the latest response. */
  status: string;
  autoFocus: boolean;
  act: RowActions;
}

export const CheckRow = memo(function CheckRow(props: RowProps) {
  const { row, index, act } = props;
  const number = index + 1;
  const foreign = isForeign(row);
  return (
    <li className={clsx(styles.row, !row.enabled && styles.off)}>
      <Checkbox
        hideLabel
        label={t('Turn on row {number}', { number })}
        checked={row.enabled}
        onChange={(enabled) => act.change(index, { ...row, enabled })}
      />
      {foreign ? (
        <p className={styles.foreign}>
          {t('A newer {app} wrote this row; this version only keeps it as is: {what}', {
            what: `${row.check} ${row.path} ${row.is} ${valueText(row)}`,
          })}
        </p>
      ) : (
        <Cells {...props} />
      )}
      <Result result={props.result} />
      <span className={styles.actions}>
        <Menu align="end" items={() => act.menu(index)}>
          <IconButton
            label={t('More for row {number}', { number })}
            icon={MoreHorizontal}
            size="sm"
          />
        </Menu>
        <IconButton
          data-remove
          label={t('Delete row {number}', { number })}
          icon={Trash2}
          size="sm"
          onClick={() => act.remove(index)}
        />
      </span>
      <Notes {...props} />
    </li>
  );
});

function Cells(props: RowProps) {
  const { row, index, variables, examples, status, autoFocus, act, offered } = props;
  const onChange = (next: CheckDoc) => act.change(index, next);
  const number = index + 1;
  const subject = isSubject(row.check) ? row.check : 'status';
  const hasPath = needsPath(row.check);
  return (
    <>
      <div className={styles.what}>
        <Select
          label={t('What to check in row {number}', { number })}
          className={styles.subject}
          value={subject}
          options={subjectOptions(examples !== null)}
          onChange={(check) => onChange(withSubject(row, check, status))}
        />
        {hasPath && (
          <VariableField
            label={t('Where to look in row {number}', { number })}
            value={row.path}
            onChange={(path) => onChange({ ...row, path })}
            // These two path kinds are read while editing, before variables have values.
            variables={['json', 'schema', 'xpath'].includes(row.check) ? [] : variables}
            suggestions={offered(row.check)}
            placeholder={placeholderOf(row.check)}
            place={`/checks/${index}/path`}
            className={styles.path}
            autoFocus={autoFocus}
            onEnter={() => act.add(index)}
          />
        )}
        {row.check === 'example' && (
          <Select
            label={t('Example to compare in row {number}', { number })}
            className={styles.path}
            value={row.path}
            options={[...new Set([row.path, ...(examples ?? [])])].map((name) => ({
              value: name,
              label: name || t('Choose an example'),
            }))}
            onChange={(path) => onChange({ ...row, path })}
          />
        )}
      </div>
      {row.check === 'schema' || row.check === 'example' ? (
        <span className={styles.fixed}>{t('matches')}</span>
      ) : (
        <Select
          label={t('How to compare in row {number}', { number })}
          value={row.is}
          options={opOptions(subject)}
          onChange={(is) => onChange(withOp(row, is))}
        />
      )}
      <Expected {...props} autoFocus={autoFocus && !hasPath} />
    </>
  );
}

const placeholderOf = (check: string): string => {
  if (check === 'header') return 'Content-Type';
  if (check === 'cookie') return t('Cookie name');
  if (check === 'xpath') return '//item[1]/name';
  if (check === 'css') return 'ul li, a@href';
  return check === 'schema' ? t('Whole body') : '$.data.id';
};

/** The expected value field, depending on the operator. */
function Expected({ row, index, variables, autoFocus, act }: RowProps) {
  const number = index + 1;
  const label = t('Expected value in row {number}', { number });
  const value = valueText(row);
  const set = (next: string) => act.change(index, { ...row, value: next });
  const field = {
    variables,
    autoFocus,
    onEnter: () => act.add(index),
    place: `/checks/${index}/value`,
    className: styles.value,
  };
  if (row.check === 'example' || !needsValue(row.is)) return <span />;
  if (row.check === 'schema') {
    return (
      <VariableField
        {...field}
        label={label}
        value={value}
        onChange={set}
        placeholder={'{ "type": "object", "required": ["id"] }'}
        multiline
        onEnter={undefined}
      />
    );
  }
  if (row.is === 'type') {
    return <Select label={label} value={value} options={typeOptions()} onChange={set} />;
  }
  if (row.is === 'between') {
    const [from = '', ...rest] = value.split('..');
    const to = rest.join('..');
    return (
      <span className={styles.range}>
        <VariableField
          {...field}
          label={t('From, in row {number}', { number })}
          value={from}
          onChange={(next) => set(`${next}..${to}`)}
          placeholder={t('from')}
        />
        <VariableField
          {...field}
          autoFocus={false}
          place={undefined}
          label={t('To, in row {number}', { number })}
          value={to}
          onChange={(next) => set(`${from}..${next}`)}
          placeholder={t('to')}
        />
      </span>
    );
  }
  return (
    <VariableField
      {...field}
      label={label}
      value={value}
      onChange={set}
      placeholder={t('expected')}
    />
  );
}

function Result({ result }: { result: TestView | undefined }) {
  if (!result) return <span />;
  const [Icon, label] = {
    passed: [Check, t('Passed')] as const,
    failed: [X, t('Failed')] as const,
    skipped: [CircleSlash, t('Skipped')] as const,
  }[result.state];
  return (
    <span className={clsx(styles.result, styles[result.state])}>
      <Icon size={14} role="img" aria-label={label} />
    </span>
  );
}

function Notes({ row, title, problem, result, isMissed }: RowProps) {
  const broken = row.is === 'matches' && row.check !== 'schema' && badPattern(valueText(row));
  const warning = isForeign(row)
    ? null
    : broken
      ? t('Invalid regular expression')
      : problem && sentence(problem);
  // A badly written row also fails for the reason stated above.
  const failed = result?.state === 'failed' && !warning ? result.message : null;
  return (
    <>
      {row.name && <p className={styles.note}>{t('Test name: {name}', { name: title })}</p>}
      {warning && <p className={clsx(styles.note, styles.warning)}>{warning}</p>}
      {isMissed && !warning && (
        <p className={clsx(styles.note, styles.warning)}>
          {t('The last send never reached this row because the Post-response script failed')}
        </p>
      )}
      {failed && (
        <p className={clsx(styles.note, styles.failed, 'selectable')}>
          {t('Last send: {message}', { message: fromEngine(failed) })}
        </p>
      )}
    </>
  );
}

/** `/pattern/i` or just `pattern`. Text with `{{variables}}` is only known at run time. */
function badPattern(text: string): boolean {
  if (!text || text.includes('{{')) return false;
  const [, source = text, flags = ''] = /^\/(.*)\/([a-z]*)$/s.exec(text) ?? [];
  try {
    new RegExp(source, flags.replace('g', ''));
    return false;
  } catch {
    return true;
  }
}
