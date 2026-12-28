import { Ban, Check } from 'lucide-react';
import { t } from '@/i18n';
import { Tooltip } from '@/ui/Tooltip';
import styles from './ColorPicker.module.css';
import { COLORS } from './colors';

interface Props {
  value: string;
  onChange: (color: string) => void;
}

/** Màu giúp nhận ra ngay đang đứng ở môi trường nào, nhất là môi trường chạy thật. */
export function ColorPicker({ value, onChange }: Props) {
  const options = [{ value: '', name: () => t('No color') }, ...COLORS];
  const isKnown = options.some((option) => option.value === value);
  return (
    <div role="radiogroup" aria-label={t('Color')} className={styles.picker}>
      {(isKnown ? options : [...options, { value, name: () => value }]).map((option) => {
        const chosen = option.value === value;
        return (
          <Tooltip key={option.value} content={option.name()}>
            {/* biome-ignore lint/a11y/useSemanticElements: ô màu không vẽ được bằng input radio */}
            <button
              type="button"
              role="radio"
              aria-checked={chosen}
              aria-label={option.name()}
              className={styles.swatch}
              style={option.value ? { background: option.value } : undefined}
              onClick={() => onChange(option.value)}
            >
              {chosen && option.value && <Check size={12} strokeWidth={3} aria-hidden />}
              {!option.value && <Ban size={13} aria-hidden />}
            </button>
          </Tooltip>
        );
      })}
    </div>
  );
}
