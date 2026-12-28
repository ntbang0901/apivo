import clsx from 'clsx';
import { type KeyboardEvent, useState } from 'react';
import type { EnvironmentDoc, LocalValue } from '@/engine/api';
import { t } from '@/i18n';
import { amendItem } from '@/state/docs';
import { readEnvironment } from '@/state/environments';
import { declareVariable } from '@/state/keepVariable';
import { valueText } from '@/state/localValues';
import { nodeOf, useTree } from '@/state/tree';
import { attempt } from '../../parts/items';
import { undoable } from '../../parts/undo';
import styles from './CompareTab.module.css';
import { type Cell, lacks, withValue } from './rows';

interface Props {
  /** Môi trường của cột này. */
  id: string;
  name: string;
  secret: boolean;
  cell: Cell;
  /** Giá trị riêng của máy này, ở chính nơi mà ô này lấy giá trị. */
  local: LocalValue | undefined;
}

export function CompareCell(props: Props) {
  const { id, name, secret, cell, local } = props;
  const environment = useTree(({ nodes }) => nodes[id]?.name ?? '');
  const label = t('{name} in {environment}', { name, environment });
  return (
    <td
      className={clsx(
        lacks(cell.state) && styles.missing,
        cell.state === 'inherited' && styles.inherited,
      )}
    >
      {secret ? (
        <SecretInput key={`${local !== undefined}`} {...props} label={label} />
      ) : (
        <PlainInput {...props} label={label} />
      )}
      <Note cell={cell} secret={secret} local={local} />
    </td>
  );
}

const MOST_ROWS = 4;

const textIn = (cell: Cell) => (cell.state === 'missing' ? '' : valueText(cell.row.value));

/** Nơi khác giữ biến này bí mật, còn ở đây ai mở file cũng đọc được. */
const isExposed = (cell: Cell) =>
  (cell.state === 'own' || cell.state === 'inherited') &&
  !cell.row.secret &&
  valueText(cell.row.value) !== '';

function PlainInput({ id, name, cell, label }: Props & { label: string }) {
  // Giá trị chỉ có trên máy này hiện mờ, vì gõ vào đây là ghi vào file.
  const value = cell.state === 'local' ? '' : textIn(cell);
  /** `null` khi người dùng không gõ gì, nên ô luôn hiện đúng giá trị mới nhất. */
  const [typed, setTyped] = useState<string | null>(null);
  const done = () => {
    if (typed !== null && typed !== value) void write(id, name, typed);
    setTyped(null);
  };
  return (
    <textarea
      aria-label={label}
      className={styles.value}
      rows={Math.min(MOST_ROWS, (typed ?? value).split('\n').length)}
      value={typed ?? value}
      placeholder={cell.state === 'missing' ? t('Missing') : textIn(cell) || t('empty')}
      spellCheck={false}
      autoComplete="off"
      onChange={(event) => setTyped(event.target.value)}
      onBlur={done}
      onKeyDown={(event) => move(event, () => setTyped(null))}
    />
  );
}

function SecretInput({ id, name, cell, local, label }: Props & { label: string }) {
  const [typed, setTyped] = useState('');
  const has = (local !== undefined && !local.removed) || isExposed(cell);
  const done = () => {
    if (!typed) return;
    setTyped('');
    void attempt(t("Couldn't store the value"), () =>
      declareVariable({ scope: id, name, value: typed, secret: true }),
    );
  };
  return (
    <input
      type="password"
      aria-label={label}
      className={styles.value}
      value={typed}
      placeholder={
        has ? '••••••••' : cell.state === 'missing' ? t('Missing') : t('Not on this machine yet')
      }
      autoComplete="off"
      onChange={(event) => setTyped(event.target.value)}
      onBlur={done}
      onKeyDown={(event) => move(event, () => setTyped(''))}
    />
  );
}

function Note({
  cell,
  secret,
  local,
}: {
  cell: Cell;
  secret: boolean;
  local: LocalValue | undefined;
}) {
  if (cell.state === 'off') return <small>{t('This row is turned off')}</small>;
  if (cell.state === 'inherited') {
    return <small>{t('From {name}', { name: nodeOf(cell.from)?.name ?? '' })}</small>;
  }
  if (cell.state === 'local') return <small>{t('Only on this machine')}</small>;
  if (secret && isExposed(cell)) {
    return <small className={styles.exposed}>{t('Plain text in the file')}</small>;
  }
  if (secret || cell.state !== 'own' || !local) return null;
  if (local.removed) return <small>{t('On this machine, a script deleted the variable')}</small>;
  const own = valueText(local.value);
  return own === valueText(cell.row.value) ? null : (
    <small title={own}>{t('This machine uses: {value}', { value: own })}</small>
  );
}

/** Enter là xong ô này và xuống ô dưới, để điền cả một cột mà không cần chuột. */
function move(event: KeyboardEvent<HTMLElement>, forget: () => void): void {
  if (event.nativeEvent.isComposing) return;
  if (event.key === 'Escape') forget();
  if (event.key !== 'Enter' || event.shiftKey) return;
  event.preventDefault();
  const column = event.currentTarget.closest('td')?.cellIndex ?? 0;
  const next = event.currentTarget.closest('tr')?.nextElementSibling as HTMLTableRowElement | null;
  const field = next?.cells[column]?.querySelector<HTMLElement>('input, textarea');
  if (field) field.focus();
  else event.currentTarget.blur();
}

/** Ghi giá trị chung thẳng vào file của môi trường. */
async function write(id: string, name: string, text: string): Promise<void> {
  const before = await readEnvironment(id);
  if (!before) return;
  const done = await attempt(t("Couldn't write the value"), async () => {
    await amendItem<'environment'>(id, (doc) => withValue(doc, name, text) as typeof doc);
    return true;
  });
  if (!done) return;
  undoable(
    t('Changed {name} in {environment}', { name, environment: before.name }),
    () =>
      attempt(t("Couldn't undo"), () =>
        amendItem<'environment'>(id, (doc) => ({ ...doc, variables: restored(doc, before, name) })),
      ),
    { quiet: true },
  );
}

/** Trả lại đúng những dòng của biến này, các biến khác có thể đã được sửa tiếp. */
function restored(now: EnvironmentDoc, before: EnvironmentDoc, name: string) {
  const old = before.variables.filter((one) => one.name === name);
  return now.variables.flatMap((one) => {
    if (one.name !== name) return [one];
    const back = old.shift();
    return back ? [back] : [];
  });
}
