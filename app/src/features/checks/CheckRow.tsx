import clsx from 'clsx';
import { Check, CircleSlash, MoreHorizontal, Trash2, X } from 'lucide-react';
import { memo } from 'react';
import { VariableField } from '@/editor/VariableField';
import type { CheckDoc, TestView, VisibleVariable } from '@/engine/api';
import { sentence, t } from '@/i18n';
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

/** Việc làm với một dòng, theo vị trí của nó. Không đổi qua các lần vẽ, để gõ một dòng chỉ vẽ lại dòng đó. */
export interface RowActions {
  change: (index: number, row: CheckDoc) => void;
  /** Thêm một dòng cùng kiểu ngay bên dưới. */
  add: (index: number) => void;
  remove: (index: number) => void;
  menu: (index: number) => MenuEntry[];
}

export interface RowProps {
  row: CheckDoc;
  index: number;
  /** Tên test mà dòng này sinh ra, trống khi chưa đọc xong. */
  title: string;
  /** Vì sao dòng này chưa chạy được. */
  problem: string | null;
  result: TestView | undefined;
  /** Script lỗi nên lần gửi cuối không chạy tới dòng này. */
  isMissed: boolean;
  variables: VisibleVariable[];
  /** Tên header, đường dẫn JSON… có thật trong response gần nhất. */
  offered: (check: string) => readonly string[];
  /** Tên các ví dụ đã lưu; `null` ở folder và collection, nơi không có ví dụ để so. */
  examples: readonly string[] | null;
  /** Mã trạng thái của response gần nhất. */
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
            // Hai loại đường dẫn này được đọc lúc soạn, trước khi biến có giá trị.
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

/** Ô giá trị mong đợi, tùy phép so. */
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
  // Dòng viết sai thì hỏng cũng vì lý do vừa nói ở trên.
  const failed = result?.state === 'failed' && !warning ? result.message : null;
  return (
    <>
      {row.name && <p className={styles.note}>{t('Test name: {name}', { name: title })}</p>}
      {warning && <p className={clsx(styles.note, styles.warning)}>{warning}</p>}
      {isMissed && !warning && (
        <p className={clsx(styles.note, styles.warning)}>
          {t('The last send never reached this row because the After response script failed')}
        </p>
      )}
      {failed && (
        <p className={clsx(styles.note, styles.failed, 'selectable')}>
          {t('Last send: {message}', { message: failed })}
        </p>
      )}
    </>
  );
}

/** `/mẫu/i` hoặc chỉ `mẫu`. Chữ có `{{biến}}` thì phải chạy mới biết. */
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
