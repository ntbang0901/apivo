import clsx from 'clsx';
import { Ban, Check, Pipette } from 'lucide-react';
import { useState } from 'react';
import { t } from '@/i18n';
import { ACCENTS } from '@/styles/accents';
import { inkOn } from '@/styles/look';
import { moveInRadios } from '@/ui/radios';
import { TextField } from '@/ui/TextField';
import { Tooltip } from '@/ui/Tooltip';
import styles from './LookPicker.module.css';

interface SwatchesProps {
  accent: string;
  onChoose: (accent: string) => void;
}

export function Swatches({ accent, onChoose }: SwatchesProps) {
  const isCustom = accent !== '' && !ACCENTS.some(({ value }) => value === accent);
  const all = [{ value: '', name: () => t('App color') }, ...ACCENTS];
  return (
    <div className={styles.colors}>
      <div
        role="radiogroup"
        aria-label={t('Accent color')}
        className={styles.swatches}
        onKeyDown={moveInRadios}
      >
        {all.map(({ value, name }, index) => (
          <Tooltip key={value} content={name()}>
            {/*
             * biome-ignore lint/a11y/useSemanticElements: a color swatch cannot be drawn with a radio input
             */}
            <button
              type="button"
              role="radio"
              aria-checked={value === accent}
              tabIndex={value === accent || (isCustom && index === 0) ? 0 : -1}
              aria-label={name()}
              className={styles.swatch}
              style={value ? { background: value, color: inkOn(value) } : undefined}
              onClick={() => onChoose(value)}
            >
              {!value && <Ban size={14} aria-hidden />}
              {value !== '' && value === accent && <Check size={14} strokeWidth={3} aria-hidden />}
            </button>
          </Tooltip>
        ))}
      </div>
      <OwnColor accent={accent} isCustom={isCustom} onChoose={onChoose} />
    </div>
  );
}

/** `#abc` becomes `#aabbcc`. `null` while not yet a color. */
function readColor(text: string): string | null {
  const digits = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim())?.[1]?.toLowerCase();
  if (!digits) return null;
  return `#${digits.length === 3 ? [...digits].map((digit) => digit + digit).join('') : digits}`;
}

function OwnColor({ accent, isCustom, onChoose }: SwatchesProps & { isCustom: boolean }) {
  const [text, setText] = useState<string | null>(null);
  const type = (next: string) => {
    setText(next);
    const color = readColor(next);
    if (color) onChoose(color);
  };
  return (
    <div className={styles.own}>
      <label
        className={clsx(styles.swatch, styles.custom)}
        style={isCustom ? { background: accent, color: inkOn(accent) } : undefined}
      >
        <Pipette size={13} aria-hidden />
        <input
          type="color"
          aria-label={t('Pick from the color panel')}
          value={accent || '#808080'}
          onChange={(event) => {
            setText(null);
            onChoose(event.target.value);
          }}
        />
      </label>
      <TextField
        label={t('Color code')}
        showLabel={false}
        mono
        value={text ?? accent}
        onChange={type}
        onBlur={() => setText(null)}
        placeholder="#rrggbb"
        maxLength={7}
        aria-invalid={text?.trim() && !readColor(text) ? true : undefined}
        className={styles.code}
      />
    </div>
  );
}
