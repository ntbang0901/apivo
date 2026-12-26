import { ChevronRight, Folder, Library, ListFilter, X } from 'lucide-react';
import {
  type ComponentProps,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { TextField } from '@/ui/TextField';
import { Tooltip } from '@/ui/Tooltip';
import styles from './Fields.module.css';
import { clearFilters, setNext, useSearch, usesMarks, want } from './state';

interface Props {
  problem: string | null;
  /** Dòng đang chọn trong danh sách kết quả. */
  current: string | undefined;
  onKeyDown: (event: KeyboardEvent) => void;
}

/** Ô tìm, ô thay, các lựa chọn và bộ lọc. */
export function Fields({ problem, current, onKeyDown }: Props) {
  const { wanted, next, asked } = useSearch();
  const input = useRef<HTMLInputElement>(null);
  const filtered = wanted.places.length + wanted.methods.length + wanted.tags.length;
  const [filtering, setFiltering] = useState(filtered > 0);
  const replacing = next !== null;

  // biome-ignore lint/correctness/useExhaustiveDependencies: mỗi lần được gọi tới là một lần nhận con trỏ
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [asked]);

  return (
    <>
      <div className={styles.inputs}>
        <IconButton
          label={replacing ? t('Đóng ô thay') : t('Mở ô thay')}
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
            label={t('Chữ cần tìm')}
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
              label={t('Thay bằng')}
              value={next}
              onChange={setNext}
              hint={
                wanted.regex ? t('$1 là nhóm thứ nhất trong ngoặc, $& là cả đoạn khớp.') : undefined
              }
            />
          )}
        </div>
      </div>
      <div className={styles.options}>
        <Option
          label={t('Phân biệt hoa thường')}
          on={wanted.exactCase}
          onClick={() => want({ exactCase: !wanted.exactCase })}
        >
          Aa
        </Option>
        <Option
          label={t('Phân biệt dấu tiếng Việt')}
          on={usesMarks(wanted)}
          onClick={() => want({ marks: !usesMarks(wanted) })}
        >
          {t('ắ')}
        </Option>
        <Option label={t('Cả từ')} on={wanted.word} onClick={() => want({ word: !wanted.word })}>
          <u>ab</u>
        </Option>
        <Option
          label={t('Biểu thức chính quy')}
          on={wanted.regex}
          onClick={() => want({ regex: !wanted.regex })}
        >
          .*
        </Option>
        <span className={styles.space} />
        <IconButton
          label={t('Lọc chỗ tìm')}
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

/** Bấm một nút cạnh ô tìm thì vẫn gõ tiếp được vào ô đó. */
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

/** Thêm vào danh sách nếu chưa có, bỏ ra nếu đã có. */
const flip = <T,>(list: T[], one: T): T[] =>
  list.includes(one) ? list.filter((other) => other !== one) : [...list, one];

function Filters() {
  const { places, methods, tags, within } = useSearch((state) => state.wanted);
  const nodes = useTree((state) => state.nodes);
  const known = useMemo(() => {
    const all = Object.values(nodes);
    const sorted = (list: (string | null)[]) =>
      [...new Set(list)].filter((one) => one !== null).toSorted((a, b) => a.localeCompare(b));
    return {
      methods: sorted(all.map(({ method }) => method)),
      tags: sorted(all.flatMap((node) => node.tags)),
    };
  }, [nodes]);
  const kinds = contributions('searchPlaces');
  const titles = kinds.filter(({ id }) => places.includes(id)).map(({ title }) => title());
  const entries = (list: string[], chosen: string[], change: (next: string[]) => void) =>
    list.map((one) => ({
      label: one,
      checked: chosen.includes(one),
      stay: true,
      onSelect: () => change(flip(chosen, one)),
    }));
  const any = places.length + methods.length + tags.length > 0 || within !== null;
  return (
    <div className={styles.filters}>
      <Filter
        name={t('Chỗ')}
        chosen={titles}
        entries={kinds.map(({ id, title }) => ({
          label: title(),
          checked: places.includes(id),
          stay: true,
          onSelect: () => want({ places: flip(places, id) }),
        }))}
      />
      <Filter
        name="Method"
        chosen={methods}
        entries={entries(known.methods, methods, (next) => want({ methods: next }))}
      />
      <Filter
        name={t('Nhãn')}
        chosen={tags}
        entries={entries(known.tags, tags, (next) => want({ tags: next }))}
      />
      {any && (
        <Button size="sm" variant="ghost" onClick={clearFilters}>
          {t('Bỏ lọc')}
        </Button>
      )}
    </div>
  );
}

function Filter({
  name,
  chosen,
  entries,
}: {
  name: string;
  chosen: string[];
  entries: MenuEntry[];
}) {
  if (!entries.length) return null;
  const value = chosen.length > 1 ? `${chosen[0]} +${chosen.length - 1}` : chosen[0];
  return (
    <Menu items={entries}>
      <Button size="sm" className={value ? styles.chosen : undefined}>
        {value ? `${name}: ${value}` : name}
      </Button>
    </Menu>
  );
}

/** Nơi đang tìm, luôn hiện để người dùng không quên là mình đang tìm trong một phần. */
function Within() {
  const within = useSearch((state) => state.wanted.within);
  const node = useTree(({ nodes }) => (within ? nodes[within] : undefined));
  if (!within) return null;
  const Icon = node?.kind === 'collection' ? Library : Folder;
  const name = node?.name ?? t('nơi đã bị xóa');
  return (
    <div className={styles.within}>
      <Icon size={13} aria-hidden />
      <span title={name}>{t('Chỉ trong {name}', { name })}</span>
      <IconButton
        label={t('Tìm trong cả workspace')}
        icon={X}
        size="sm"
        onClick={() => want({ within: null })}
      />
    </div>
  );
}
