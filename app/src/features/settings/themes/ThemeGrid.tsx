import { Check } from 'lucide-react';
import { type KeyboardEvent, useEffect } from 'react';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { previewTheme } from '@/state/theme';
import { type Theme, themeName } from '@/styles/themes';
import { gridStep } from './gridStep';
import styles from './ThemeGrid.module.css';
import { ThemeSample } from './ThemeSample';

interface Props {
  label: string;
  themes: Theme[];
  /** ID của theme đang được chọn ở chỗ này. */
  selected: string;
  onChoose: (theme: Theme) => void;
}

/**
 * Lưới chọn một theme. Rê chuột hay đưa phím tới là xem thử cả app, rời ra là về như cũ; chỉ bấm,
 * Enter hay phím cách mới đổi cài đặt.
 */
export function ThemeGrid({ label, themes, selected, onChoose }: Props) {
  useStopPreview();
  const contrast = t('Tương phản cao');
  const hasSelected = themes.some(({ id }) => id === selected);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Escape') return previewTheme(null);
    const cards = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')];
    const index = cards.indexOf(document.activeElement as HTMLElement);
    const columns = cards.filter((card) => card.offsetTop === cards[0]?.offsetTop).length;
    const next = index < 0 ? null : gridStep(event.key, index, cards.length, columns || 1);
    if (next === null) return;
    event.preventDefault();
    cards[next]?.focus();
    previewTheme(themes[next]?.id ?? null);
  };
  // Không xem thử theo `onFocus` hay `onPointerEnter`: đóng bảng lệnh hay quay lại cửa sổ cũng gây ra
  // hai sự kiện đó, dù người dùng không đụng gì tới lưới.
  const onKeyUp = ({ key, target, metaKey, ctrlKey, altKey }: KeyboardEvent<HTMLDivElement>) => {
    if (key !== 'Tab' || metaKey || ctrlKey || altKey) return;
    previewTheme((target as HTMLElement).dataset.theme ?? null);
  };
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={styles.grid}
      onKeyDown={onKeyDown}
      onKeyUp={onKeyUp}
      onPointerLeave={() => previewTheme(null)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) previewTheme(null);
      }}
    >
      {themes.map((theme, index) => (
        // biome-ignore lint/a11y/useSemanticElements: thẻ có hình xem trước không vẽ được bằng input radio
        <button
          key={theme.id}
          type="button"
          role="radio"
          aria-checked={theme.id === selected}
          aria-label={themeName(theme)}
          aria-description={theme.highContrast ? contrast : undefined}
          tabIndex={theme.id === selected || (!hasSelected && index === 0) ? 0 : -1}
          data-theme={theme.id}
          className={styles.card}
          onPointerMove={() => previewTheme(theme.id)}
          onClick={() => onChoose(theme)}
        >
          <ThemeSample theme={theme} />
          <span className={styles.foot}>
            <span className={styles.name}>{themeName(theme)}</span>
            {theme.highContrast && !isNamed(theme, contrast) && (
              <span className={styles.tag}>{contrast}</span>
            )}
            {theme.id === selected && <Check size={15} strokeWidth={3} aria-hidden />}
          </span>
        </button>
      ))}
    </div>
  );
}

/** Tên tiếng Anh của theme tương phản cao đã nói điều đó, thêm nhãn nữa là chật thẻ. */
const isNamed = (theme: Theme, tag: string) =>
  themeName(theme).toLowerCase().includes(tag.toLowerCase());

/** Tab cài đặt bị ẩn hay đóng thì không còn sự kiện chuột nào tới để trả theme về. */
function useStopPreview(): void {
  const active = useTabs((state) => state.active);
  // biome-ignore lint/correctness/useExhaustiveDependencies: đổi tab là phải thôi xem thử
  useEffect(() => () => previewTheme(null), [active]);
}
