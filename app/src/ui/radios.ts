import type { KeyboardEvent } from 'react';

const STEPS: Record<string, number> = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };

/** Mũi tên trong một nhóm chọn một: sang ô kế bên và chọn luôn nó, như ô radio của trình duyệt. */
export function moveInRadios(event: KeyboardEvent<HTMLElement>): void {
  const step = STEPS[event.key];
  const radios = [
    ...event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]:not(:disabled)'),
  ];
  const index = radios.indexOf(document.activeElement as HTMLElement);
  if (!step || index < 0) return;
  event.preventDefault();
  const next = radios.at((index + step) % radios.length);
  next?.focus();
  next?.click();
}
