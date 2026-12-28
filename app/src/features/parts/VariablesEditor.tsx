import clsx from 'clsx';
import { Columns2, Lock, LockOpen, X } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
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
import { attempt } from './items';
import { LocalOnly } from './LocalOnly';
import { undoable } from './undo';
import styles from './VariablesEditor.module.css';
import { CurrentCell } from './VariablesEditorCurrent';
import { changeable, persist, reset } from './VariablesEditorPersist';
import { SecretValue } from './VariablesEditorSecret';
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
    attempt(t("Couldn't store the value"), async () => {
      const value = localOf(row.name)?.value ?? row.value;
      if (row.name && valueText(value)) {
        await call('variables.set', { scope, name: row.name, value, secret: true });
        toast(t('Value moved to the encrypted store'), {
          kind: 'ok',
          description: t('Save to remove it from the file.'),
        });
      }
      update(index, { secret: true, value: null });
    });
  const expose = async (index: number, row: VariableDoc) => {
    const ok = await confirm({
      title: t('Make “{name}” no longer secret?', { name: row.name }),
      message: t('The value will be written as plain text in a workspace file.'),
      confirmLabel: t('Make it plain'),
      danger: true,
    });
    if (!ok) return;
    await attempt(t("Couldn't read the value"), async () => {
      const value = await call('variables.reveal', { scope, name: row.name });
      update(index, { secret: false, value: value ?? '' });
      await call('variables.forget', { scope, name: row.name });
    });
  };
  /** File chỉ giữ tên mục. Giá trị cất riêng trên máy này được ưu tiên hơn, nên phải bỏ nó đi. */
  const link = (index: number, row: VariableDoc, place: string) =>
    attempt(t("Couldn't use the vault value"), async () => {
      const own = row.name ? localOf(row.name) : undefined;
      const { name } = row;
      if (own && !own.removed) {
        const value = own.secret ? await call('variables.reveal', { scope, name }) : own.value;
        await call('variables.forget', { scope, name });
        const back = () =>
          attempt(t("Couldn't undo"), () =>
            call('variables.set', { scope, name, value, secret: own.secret }),
          );
        undoable(t('Removed the local value of “{name}” to use the vault instead', { name }), back);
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
    void attempt(t("Couldn't move the value to the new name"), () =>
      copyValue(scope, old, row.name),
    );
  };

  return (
    <section aria-label={t('Variables')} className={styles.section}>
      <header className={styles.header}>
        <h3 className={styles.title}>{t('Variables')}</h3>
        {tools}
        <div className={styles.headerEnd}>
          {all && (
            <>
              <Tooltip content={t('Write every Current value into Initial')}>
                <Button
                  size="sm"
                  disabled={!all.persist.length}
                  onClick={() => void persist(scope, rows, all.persist, all.secrets)}
                >
                  Persist all
                </Button>
              </Tooltip>
              <Tooltip content={t('Drop every Current value')}>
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
            label={t('Initial and Current columns')}
            icon={Columns2}
            size="sm"
            active={two}
            onClick={() => changeSettings({ variableColumns: two ? 'one' : 'two' })}
          />
        </div>
      </header>
      <Table
        label={t('Variables')}
        columns={[
          t('Name'),
          two ? { key: 'values', head: <PairHead /> } : t('Value'),
          t('Description'),
        ]}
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
                    label={
                      row.secret ? t('Make it plain') : t('Keep it secret, never written to a file')
                    }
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
                          ? t('Initial, row {row}', { row: index + 1 })
                          : t('Value, row {row}', { row: index + 1 })
                      }
                      place={`/variables/${index}/value`}
                      value={valueText(row.value)}
                      onChange={(text) => update(index, { value: likeBefore(text, row.value) })}
                      variables={variables}
                      placeholder={extra ? t('Value') : undefined}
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
                aria-label={t('Description, row {row}', { row: index + 1 })}
                value={row.description}
                placeholder={extra ? t('Description') : undefined}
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
      <Tooltip content={t('Stored in the file, can be shared')}>
        <span>Initial</span>
      </Tooltip>
      <Tooltip content={t('Only on this machine, used when sending')}>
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
    <div className={two ? styles.pair : styles.single}>
      {two ? <div>{initial}</div> : initial}
      {children}
    </div>
  );
}

const NotInFile = () => <span className={styles.none}>{t('Not in the file')}</span>;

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
        label={t('Name, row {row}', { row: index + 1 })}
        place={`/variables/${index}/name`}
        value={row.name}
        onChange={onChange}
        variables={variables}
        placeholder={extra ? t('Variable name') : undefined}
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
    attempt(t("Couldn't clear the local value"), () => call('variables.forget', { scope, name }));
  const shown = local.secret ? '••••••' : valueText(local.value);
  return (
    <div className={styles.local}>
      <span className={styles.localValue}>
        {local.removed
          ? t('On this machine, a script deleted the variable')
          : t('This machine uses: {value}', { value: shown })}
      </span>
      {!local.removed && !local.secret && (
        <button
          type="button"
          onClick={() => {
            onKeep(local.value);
            void forget();
          }}
        >
          {t('Write to file')}
        </button>
      )}
      <button type="button" onClick={() => void forget()}>
        {t('Clear')}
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
        {t('From the vault: {name}', { name })}
      </button>
      {trouble && <span className={styles.trouble}>{trouble}</span>}
      <IconButton label={t('Stop using the vault')} icon={X} size="sm" onClick={onDrop} />
    </div>
  );
}
