import type { FocusEvent, RefObject } from 'react';
import { t } from '@/i18n';
import { splitTemplate } from './template';
import type { Spot } from './VariableField';
import styles from './VariableField.module.css';

interface Props {
  text: string;
  /** Lớp chữ tô màu, nơi mỗi biến và đoạn đường dẫn mang `data-from`. */
  layer: RefObject<HTMLDivElement | null>;
  input: RefObject<HTMLTextAreaElement | null>;
  spots: readonly Spot[];
  onVariable: (chip: HTMLElement) => void;
  onSpot: ((spot: Spot) => void) | undefined;
}

/**
 * Chỗ dừng cho phím Tab ở từng `{{biến}}` và đoạn đường dẫn, vì lớp chữ nằm dưới ô gõ không nhận
 * được con trỏ. Nút trong suốt, không nhận chuột, chỉ đặt đè lên chữ khi được đứng vào.
 */
export function VariableStops({ text, layer, input, spots, onVariable, onSpot }: Props) {
  const chipAt = (from: number) =>
    layer.current?.querySelector<HTMLElement>(`[data-from="${from}"]`) ?? null;
  const place = (from: number) => (event: FocusEvent<HTMLButtonElement>) => {
    const chip = chipAt(from);
    const box = input.current;
    if (!chip || !box || !layer.current) return;
    const end = chip.offsetLeft + chip.offsetWidth;
    // Địa chỉ dài thì chữ này có thể đang nằm ngoài khung: cuộn cả hai lớp cho nó lộ ra.
    if (chip.offsetLeft < box.scrollLeft || end > box.scrollLeft + box.clientWidth) {
      box.scrollLeft = chip.offsetLeft - 8;
      layer.current.scrollLeft = box.scrollLeft;
    }
    Object.assign(event.currentTarget.style, {
      left: `${chip.offsetLeft - layer.current.scrollLeft}px`,
      top: `${chip.offsetTop - layer.current.scrollTop}px`,
      width: `${chip.offsetWidth}px`,
      height: `${chip.offsetHeight}px`,
    });
  };
  const variables = splitTemplate(text).flatMap(({ from, name }) =>
    name === undefined
      ? []
      : {
          from,
          label: t('Open variable {name}', { name }),
          run: () => {
            const chip = chipAt(from);
            if (chip) onVariable(chip);
          },
        },
  );
  const paths = onSpot
    ? spots
        .filter(({ tone }) => tone !== 'suggest')
        .map((spot) => ({
          from: spot.from,
          label: t('Go to the value of {name}', { name: text.slice(spot.from, spot.to) }),
          run: () => onSpot(spot),
        }))
    : [];
  return [...variables, ...paths]
    .sort((a, b) => a.from - b.from)
    .map(({ from, label, run }) => (
      <button
        key={from}
        type="button"
        className={styles.stop}
        aria-label={label}
        onFocus={place(from)}
        onClick={run}
      />
    ));
}
