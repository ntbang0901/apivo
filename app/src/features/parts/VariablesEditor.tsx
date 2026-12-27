import clsx from 'clsx';
import { Columns2, Eye, EyeOff, Lock, LockOpen, X } from 'lucide-react';
import { type ReactNode, useRef, useState } from 'react';
import { PlacedInput } from '@/editor/place';
import { useRows } from '@/editor/rows';
import { Cell, Table, TableRow } from '@/editor/Table';
import { variableTools } from '@/editor/tools';
import { likeBefore } from '@/editor/ValueForm';
import { VariableField } from '@/editor/VariableField';
import type { LocalValue, VariableDoc, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useLocalValues, valueText } from '@/state/localValues';
import { changeSettings, useSettings } from '@/state/settings';
import { useVaultItems, vaultTrouble } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Tooltip } from '@/ui/Tooltip';
import { toast } from '@/ui/toast';
import { copyValue } from './copyValue';
import { useHeldText } from './heldText';
import { attempt } from './items';
import { LocalOnly } from './LocalOnly';
import { undoable } from './undo';
import styles from './VariablesEditor.module.css';
import { CurrentCell } from './VariablesEditorCurrent';
import { changeable, persist, reset } from './VariablesEditorPersist';
import { VaultPick, vaultItemIn } from './VaultPick';

interface Props {
  /** Collection, môi trường hoặc `globals`. */
  scope: string;
  rows: VariableDoc[];
  onChange: (rows: VariableDoc[]) => void;
  variables: VisibleVariable[];
  /** Phần nằm cạnh tiêu đề. */
  tools?: ReactNode;
}

/** Chỗ `{{vault:tên}}` mà biến bí mật này lấy giá trị từ đó. Trống khi nó tự giữ giá trị. */
const linkOf = ({ secret, value }: VariableDoc): string =>
  secret && typeof value === 'string' && vaultItemIn(value) !== null ? value : '';

const blankVariable = (): VariableDoc => ({
  name: '',
  value: '',
  description: '',
  secret: false,
  enabled: true,
});

/**
 * Bảng biến. Giá trị chung nằm trong file; giá trị riêng do script hoặc người dùng đặt chỉ nằm trên
 * máy này. Kiểu một cột hiện giá trị riêng ngay dưới giá trị chung, kiểu hai cột đặt chúng cạnh nhau
 * dưới tên Initial và Current như Postman.
 */
export function VariablesEditor({ scope, rows, onChange, variables, tools }: Props) {
  const local = useLocalValues(scope);
  const { list, update, remove, move } = useRows({ rows, onChange, blank: blankVariable });
  const localOf = (name: string) => local.find((one) => one.name === name);
  const two = useSettings((settings) => settings.variableColumns === 'two');
  const all = two ? changeable(rows, local) : null;

  const hide = (index: number, row: VariableDoc) =>
    attempt(t('Chưa cất được giá trị'), async () => {
      const value = localOf(row.name)?.value ?? row.value;
      if (row.name && valueText(value)) {
        await call('variables.set', { scope, name: row.name, value, secret: true });
        toast(t('Đã cất giá trị vào kho mã hóa'), {
          kind: 'ok',
          description: t('Lưu lại để xóa nó khỏi file.'),
        });
      }
      update(index, { secret: true, value: null });
    });
  const expose = async (index: number, row: VariableDoc) => {
    const ok = await confirm({
      title: t('Bỏ bí mật cho “{name}”?', { name: row.name }),
      message: t('Giá trị sẽ được ghi thành chữ thường vào file của workspace.'),
      confirmLabel: t('Bỏ bí mật'),
      danger: true,
    });
    if (!ok) return;
    await attempt(t('Chưa đọc được giá trị'), async () => {
      const value = await call('variables.reveal', { scope, name: row.name });
      update(index, { secret: false, value: value ?? '' });
      await call('variables.forget', { scope, name: row.name });
    });
  };
  /** File chỉ giữ tên mục. Giá trị cất riêng trên máy này được ưu tiên hơn, nên phải bỏ nó đi. */
  const link = (index: number, row: VariableDoc, place: string) =>
    attempt(t('Chưa lấy được từ két'), async () => {
      const own = row.name ? localOf(row.name) : undefined;
      const { name } = row;
      if (own && !own.removed) {
        const value = own.secret ? await call('variables.reveal', { scope, name }) : own.value;
        await call('variables.forget', { scope, name });
        const back = () =>
          attempt(t('Chưa hoàn tác được'), () =>
            call('variables.set', { scope, name, value, secret: own.secret }),
          );
        undoable(t('Đã bỏ giá trị riêng của “{name}” để lấy từ két', { name }), back);
      }
      update(index, { secret: true, value: place });
    });
  /** Giá trị riêng đi theo biến khi biến đổi tên. */
  const renamed = (before: string, row: VariableDoc) => {
    if (before && row.name && before !== row.name) {
      void variableTools().renamed?.(scope, before, row.name);
    }
    const old = localOf(before);
    if (!before || !row.name || before === row.name || !old || localOf(row.name)) return;
    void attempt(t('Chưa chuyển được giá trị sang tên mới'), () => copyValue(scope, old, row.name));
  };

  return (
    <section aria-label={t('Biến')} className={styles.section}>
      <header className={styles.header}>
        <h3 className={styles.title}>{t('Biến')}</h3>
        {tools}
        <div className={styles.headerEnd}>
          {all && (
            <>
              <Tooltip content={t('Ghi mọi giá trị Current vào Initial')}>
                <Button
                  size="sm"
                  disabled={!all.persist.length}
                  onClick={() => void persist(scope, rows, all.persist, all.secrets)}
                >
                  Persist all
                </Button>
              </Tooltip>
              <Tooltip content={t('Bỏ mọi giá trị Current')}>
                <Button
                  size="sm"
                  disabled={!all.reset.length}
                  onClick={() => void reset(scope, all.reset, all.secrets)}
                >
                  Reset all
                </Button>
              </Tooltip>
            </>
          )}
          <IconButton
            label={t('Hai cột Initial và Current')}
            icon={Columns2}
            size="sm"
            active={two}
            onClick={() => changeSettings({ variableColumns: two ? 'one' : 'two' })}
          />
        </div>
      </header>
      <Table
        label={t('Biến')}
        columns={[t('Tên'), two ? { key: 'values', head: <PairHead /> } : t('Giá trị'), t('Mô tả')]}
        onMove={move}
      >
        {list.map(({ key, row, extra }, index) => (
          <TableRow
            key={key}
            index={index}
            extra={extra}
            name={row.name}
            enabled={row.enabled}
            onToggle={(enabled) => update(index, { enabled })}
            onRemove={() => remove(index)}
            actions={
              <>
                <VaultPick
                  value={linkOf(row)}
                  suggestedName={row.name}
                  size="sm"
                  onPick={(place) => void link(index, row, place)}
                />
                {!linkOf(row) && (
                  <IconButton
                    label={row.secret ? t('Bỏ bí mật') : t('Giữ bí mật, không ghi vào file')}
                    icon={row.secret ? Lock : LockOpen}
                    size="sm"
                    active={row.secret}
                    onClick={() => void (row.secret ? expose(index, row) : hide(index, row))}
                  />
                )}
              </>
            }
          >
            <Cell>
              <NameCell
                row={row}
                index={index}
                extra={extra}
                variables={variables}
                onChange={(name) => update(index, { name })}
                onRenamed={(before) => renamed(before, row)}
                onRename={() => void variableTools().rename?.(scope, row.name)}
              />
            </Cell>
            <Cell>
              {row.secret && linkOf(row) && !localOf(row.name) ? (
                <VaultLink place={linkOf(row)} onDrop={() => update(index, { value: null })} />
              ) : row.secret ? (
                <Values two={two} initial={<NotInFile />}>
                  <SecretValue
                    scope={scope}
                    name={row.name}
                    saved={localOf(row.name)}
                    index={index}
                  />
                </Values>
              ) : (
                <Values
                  two={two}
                  initial={
                    <VariableField
                      plain
                      multiline
                      label={
                        two
                          ? t('Initial, dòng {row}', { row: index + 1 })
                          : t('Giá trị, dòng {row}', { row: index + 1 })
                      }
                      place={`/variables/${index}/value`}
                      value={valueText(row.value)}
                      onChange={(text) => update(index, { value: likeBefore(text, row.value) })}
                      variables={variables}
                      placeholder={extra ? t('Giá trị') : undefined}
                      dim={!row.enabled}
                    />
                  }
                >
                  {!two && (
                    <LocalNote
                      scope={scope}
                      row={row}
                      local={localOf(row.name)}
                      onKeep={(value) => update(index, { value })}
                    />
                  )}
                  {two && !extra && (
                    <CurrentCell
                      scope={scope}
                      row={row}
                      rows={rows}
                      index={index}
                      local={localOf(row.name)}
                      variables={variables}
                    />
                  )}
                </Values>
              )}
            </Cell>
            <Cell>
              <PlacedInput
                place={`/variables/${index}/description`}
                className={styles.description}
                aria-label={t('Mô tả, dòng {row}', { row: index + 1 })}
                value={row.description}
                placeholder={extra ? t('Mô tả') : undefined}
                onChange={(event) => update(index, { description: event.target.value })}
              />
            </Cell>
          </TableRow>
        ))}
      </Table>
      <LocalOnly scope={scope} rows={rows} onAdd={(row) => onChange([...rows, row])} />
    </section>
  );
}

/** Tiêu đề của hai cột giá trị. Tên giữ tiếng Anh như Postman, lời giải thích thì dịch. */
function PairHead() {
  return (
    <span className={clsx(styles.pair, styles.pairHead)}>
      <Tooltip content={t('Nằm trong file, chia sẻ được')}>
        <span>Initial</span>
      </Tooltip>
      <Tooltip content={t('Chỉ trên máy này, dùng khi gửi')}>
        <span>Current</span>
      </Tooltip>
    </span>
  );
}

/** Giá trị trong file và phần đi kèm: xếp chồng ở kiểu một cột, đặt cạnh nhau ở kiểu hai cột. */
function Values({
  two,
  initial,
  children,
}: {
  two: boolean;
  initial: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className={two ? styles.pair : undefined}>
      {two ? <div>{initial}</div> : initial}
      {children}
    </div>
  );
}

const NotInFile = () => <span className={styles.none}>{t('Không nằm trong file')}</span>;

interface NameProps {
  row: VariableDoc;
  index: number;
  extra: boolean;
  variables: VisibleVariable[];
  onChange: (name: string) => void;
  onRenamed: (before: string) => void;
  /** Đổi tên ở cả những nơi đang dùng. */
  onRename: () => void;
}

function NameCell({ row, index, extra, variables, onChange, onRenamed, onRename }: NameProps) {
  const before = useRef(row.name);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ nghe focus của ô nhập bên trong
    <div
      onFocus={() => {
        before.current = row.name;
      }}
      onBlur={() => onRenamed(before.current)}
    >
      <VariableField
        plain
        label={t('Tên, dòng {row}', { row: index + 1 })}
        place={`/variables/${index}/name`}
        value={row.name}
        onChange={onChange}
        variables={variables}
        placeholder={extra ? t('Tên biến') : undefined}
        dim={!row.enabled}
        onKeyDown={(event) => {
          if (event.key !== 'F2' || !row.name) return;
          event.preventDefault();
          onRename();
        }}
      />
    </div>
  );
}

interface NoteProps {
  scope: string;
  row: VariableDoc;
  local: LocalValue | undefined;
  onKeep: (value: VariableDoc['value']) => void;
}

/** Giá trị mà máy này đang thật sự dùng, khi nó khác giá trị chung. */
function LocalNote({ scope, row, local, onKeep }: NoteProps) {
  if (!local || !row.name) return null;
  const { name } = row;
  const same = !local.removed && !local.secret && valueText(local.value) === valueText(row.value);
  if (same) return null;
  const forget = () =>
    attempt(t('Chưa bỏ được giá trị riêng'), () => call('variables.forget', { scope, name }));
  const shown = local.secret ? '••••••' : valueText(local.value);
  return (
    <div className={styles.local}>
      <span className={styles.localValue}>
        {local.removed
          ? t('Trên máy này, script đã xóa biến')
          : t('Máy này đang dùng: {value}', { value: shown })}
      </span>
      {!local.removed && !local.secret && (
        <button
          type="button"
          onClick={() => {
            onKeep(local.value);
            void forget();
          }}
        >
          {t('Ghi vào file')}
        </button>
      )}
      <button type="button" onClick={() => void forget()}>
        {t('Bỏ')}
      </button>
    </div>
  );
}

/** Biến không tự giữ giá trị mà lấy của một mục trong két. */
function VaultLink({ place, onDrop }: { place: string; onDrop: () => void }) {
  const items = useVaultItems();
  const name = vaultItemIn(place) ?? '';
  const trouble = vaultTrouble(name, items);
  return (
    <div className={styles.link}>
      <button type="button" className={styles.linkName} onClick={() => openVault(name)}>
        {t('Từ két: {name}', { name })}
      </button>
      {trouble && <span className={styles.trouble}>{trouble}</span>}
      <IconButton label={t('Thôi lấy từ két')} icon={X} size="sm" onClick={onDrop} />
    </div>
  );
}

interface SecretProps {
  scope: string;
  name: string;
  saved: LocalValue | undefined;
  index: number;
}

/** Giá trị bí mật được cất ngay khi rời ô, không chờ lưu file vì nó không nằm trong file. */
function SecretValue({ scope, name, saved, index }: SecretProps) {
  const [shown, setShown] = useState(false);
  const save = async (typed: string) => {
    if (!name) return;
    await attempt(t('Chưa cất được giá trị'), async () => {
      await call('variables.set', { scope, name, value: typed, secret: true });
      if (!shown) setText((now) => (now === typed ? null : now));
    });
  };
  const {
    draft: text,
    setDraft: setText,
    type,
    keep,
  } = useHeldText(`secret ${scope} ${name}`, save);
  const has = saved !== undefined && !saved.removed;
  const toggle = () =>
    attempt(t('Chưa đọc được giá trị'), async () => {
      if (!shown && text === null && has) {
        setText((await call('variables.reveal', { scope, name })) ?? '');
      }
      if (shown) setText(null);
      setShown(!shown);
    });
  return (
    <div className={styles.secret}>
      <input
        aria-label={t('Giá trị bí mật, dòng {row}', { row: index + 1 })}
        type={shown ? 'text' : 'password'}
        value={text ?? ''}
        placeholder={has ? '••••••••' : t('Chưa có giá trị trên máy này')}
        autoComplete="off"
        spellCheck={false}
        disabled={!name}
        onChange={(event) => type(event.target.value)}
        onBlur={keep}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && !event.nativeEvent.isComposing) keep();
        }}
      />
      <IconButton
        label={shown ? t('Ẩn giá trị') : t('Hiện giá trị')}
        icon={shown ? EyeOff : Eye}
        size="sm"
        disabled={!has && text === null}
        // Giữ focus ở ô nhập, để bấm nút này không bị coi là đã gõ xong.
        onPointerDown={(event) => event.preventDefault()}
        onClick={() => void toggle()}
      />
    </div>
  );
}
