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
/** Con trỏ ở trong ô tìm thì những phím này là của nó, không phải của lệnh trong app. */
const OWN_KEYS = 'Mod+Alt+C Mod+Alt+W Mod+Alt+R Mod+Alt+L Mod+F Mod+G Mod+Shift+G';
/** Chỉ có nghĩa khi thay được. Ở chữ chỉ đọc, chúng vẫn là gửi và lọc. */
const REPLACE_KEYS = 'Mod+Alt+F Mod+Enter';
const ROLES: [Role, () => string][] = [
  ['all', () => t('Mọi chỗ')],
  ['keys', () => t('Tên trường')],
  ['values', () => t('Giá trị§trường')],
];

/** Những gì ô tìm cần biết về chữ đang được tìm, do bên giữ chữ đó trả lời. */
export interface Finder {
  count: number;
  /** Còn nhiều hơn `count`. */
  more: boolean;
  /** Chỗ đang đứng, -1 khi chưa đứng ở chỗ nào. */
  current: number;
  /** Vì sao không tìm được: chữ ngắn cạnh ô và cả câu ở dưới. */
  problem: { short: string; why: string } | null;
  zoned: boolean;
  replaced?: number | null;
  /** Câu tìm hay cách tìm vừa đổi. */
  seek: () => void;
  step: (way: 1 | -1) => void;
  /** `false` khi chưa bôi đen đoạn nào để giới hạn. */
  toggleZone: () => boolean;
  selectAll: () => void;
  close: () => void;
  /** Thiếu thì chữ chỉ đọc. */
  replace?: { one: () => void; all: () => void; preview: () => void } | undefined;
}

interface Props {
  find: Finder;
  /** Chữ là JSON thì tìm riêng được tên trường hoặc giá trị. */
  json: boolean;
  /** Bề ngang của khung chữ bên dưới, để kéo ô không rộng quá nó. */
  room: () => number;
  /** Tên của vùng tìm, khi trên màn hình có hơn một loại. */
  label?: string | undefined;
  /** Tên của ô gõ. */
  field?: string | undefined;
  input?: RefObject<HTMLInputElement | null> | undefined;
  /** Thiếu `input` thì ô tự nhận con trỏ khi hiện ra. */
  autoFocus?: boolean;
}

/** Ô tìm và thay nổi góc trên bên phải một khung chữ. */
export function FindBox({ find, json, room, label, field, input: given, autoFocus }: Props) {
  const kept = useKept();
  const box = useRef<HTMLDivElement>(null);
  const own = useRef<HTMLInputElement>(null);
  const input = given ?? own;
  const replacement = useRef<HTMLInputElement>(null);
  const [zoneHint, setZoneHint] = useState(false);
  /** Vị trí đang xem trong những chữ đã tìm trước đó, -1 là chữ đang gõ. */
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
    if (find.replaced != null) return t('Đã thay {count} chỗ', { count: find.replaced });
    if (!kept.search) return '';
    if (problem) return problem.short;
    if (!count) return t('Không có chỗ khớp');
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
    ['caseSensitive', CaseSensitive, t('Phân biệt hoa thường'), 'Alt+Mod+C'],
    ['wholeWord', WholeWord, t('Nguyên cả từ'), 'Alt+Mod+W'],
    ['regexp', Regex, t('Biểu thức chính quy'), 'Alt+Mod+R'],
  ] as const;
  const none = !count;
  return (
    // biome-ignore lint/a11y/useSemanticElements: `<search>` chưa có trên WebKit của mọi bản macOS
    <div
      ref={box}
      role="search"
      aria-label={label}
      data-own-keys={replace ? `${OWN_KEYS} ${REPLACE_KEYS}` : OWN_KEYS}
      className={styles.find}
      style={{ width: kept.width }}
      onKeyDown={keyDown}
      // WebKit không đưa con trỏ vào nút khi bấm chuột; giữ nó ở ô đang gõ thì Esc và Enter vẫn
      // dùng được.
      onMouseDown={(event) => {
        if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
      }}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: vạch kéo được, `<hr>` không kéo được */}
      <div
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={t('Bề rộng ô tìm')}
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
          label={replace ? t('Mở ô thay') : t('Thêm lựa chọn tìm')}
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
            aria-label={field ?? t('Tìm')}
            aria-invalid={problem ? true : undefined}
            placeholder={label ?? t('Tìm')}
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
              title={t('Mọi chỗ')}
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
          label={t('Chỗ khớp trước')}
          icon={ArrowUp}
          size="sm"
          shortcut="Shift+Enter"
          disabled={none}
          onClick={() => find.step(-1)}
        />
        <IconButton
          label={t('Chỗ khớp sau')}
          icon={ArrowDown}
          size="sm"
          shortcut="Enter"
          disabled={none}
          onClick={() => find.step(1)}
        />
        <IconButton
          label={find.zoned ? t('Tìm trong cả văn bản') : t('Tìm trong chỗ đang chọn')}
          icon={TextSelect}
          size="sm"
          shortcut="Alt+Mod+L"
          active={find.zoned}
          onClick={limit}
        />
        <IconButton
          label={t('Đóng ô tìm')}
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
          {t('Bôi đen một đoạn trước đã')}
        </p>
      )}
      {kept.open && replace && (
        <div className={styles.row} data-indent>
          <div className={styles.field}>
            <input
              ref={replacement}
              aria-label={t('Thay bằng')}
              placeholder={t('Thay bằng')}
              value={kept.replace}
              spellCheck={false}
              autoComplete="off"
              onChange={(event) => {
                useKept.setState({ replace: event.target.value });
                replace.preview();
              }}
            />
            <IconButton
              label={t('Giữ kiểu hoa thường')}
              icon={CaseUpper}
              size="sm"
              active={kept.keepCase}
              onClick={() => useKept.setState({ keepCase: !kept.keepCase })}
            />
          </div>
          <Button size="sm" variant="ghost" disabled={none} onClick={replace.one}>
            {t('Thay§một')}
          </Button>
          <Button size="sm" variant="ghost" disabled={none} onClick={replace.all}>
            {t('Thay tất cả')}
          </Button>
        </div>
      )}
      {kept.open && (
        <div className={styles.row} data-indent>
          {json && (
            <div
              role="radiogroup"
              aria-label={t('Tìm trong')}
              className={styles.roles}
              onKeyDown={moveInRadios}
            >
              {ROLES.map(([role, label]) => (
                // biome-ignore lint/a11y/useSemanticElements: nút gạt nhiều ngăn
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
            {t('Chọn mọi chỗ')}
          </Button>
        </div>
      )}
    </div>
  );
}
