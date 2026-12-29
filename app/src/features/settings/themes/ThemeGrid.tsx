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
  /** ID of the theme currently chosen here. */
  selected: string;
  onChoose: (theme: Theme) => void;
}

/**
 * A grid for choosing a theme. Hovering or keyboard focus previews the whole app, leaving restores it; only
 * click, Enter or Space changes the setting.
 */
export function ThemeGrid({ label, themes, selected, onChoose }: Props) {
  useStopPreview();
  const contrast = t('High contrast');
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
  // No preview on `onFocus` or `onPointerEnter`: closing the palette or returning to the window also fires
  // them, although the user did not touch the grid.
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
        // biome-ignore lint/a11y/useSemanticElements: a card with a preview cannot be drawn with a radio input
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

/** The high contrast themes' English names already say so; another label would crowd the card. */
const isNamed = (theme: Theme, tag: string) =>
  themeName(theme).toLowerCase().includes(tag.toLowerCase());

/** A hidden or closed settings tab gets no more mouse events to restore the theme. */
function useStopPreview(): void {
  const active = useTabs((state) => state.active);
  // biome-ignore lint/correctness/useExhaustiveDependencies: changing tabs must end the preview
  useEffect(() => () => previewTheme(null), [active]);
}
