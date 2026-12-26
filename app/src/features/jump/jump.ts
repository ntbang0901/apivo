import { t } from '@/i18n';
import styles from './Jump.module.css';
import { letterOf, makeLabels } from './labels';
import { findTargets, goTo, type Target } from './targets';

let stop: (() => void) | null = null;

const make = (className = '', text = '') => {
  const element = document.createElement('div');
  element.className = className;
  element.textContent = text;
  return element;
};

/** Hiện nhãn cạnh mọi chỗ bấm được và gõ được, rồi đợi gõ một nhãn. Gọi lần nữa thì cất đi. */
export function toggleJump(): void {
  if (stop) stop();
  else start();
}

function start(): void {
  const targets = findTargets();
  if (targets.length === 0) return;
  const labels = makeLabels(targets.length);
  // Nhãn một chữ dành cho ô gõ chữ và nút chính, là nơi hay tới nhất.
  const rank = ({ element, isText }: Target) =>
    isText || element.matches('[data-primary], [type="submit"]') ? 0 : 1;
  const byLabel = new Map(
    targets.toSorted((a, b) => rank(a) - rank(b)).map((target, at) => [labels[at] ?? '', target]),
  );

  const layer = make(styles.layer ?? '');
  layer.dataset.jump = '';
  document.body.append(layer);
  // Giao diện phóng to thì một đơn vị CSS không còn là một điểm trên khung nhìn.
  const scale = layer.getBoundingClientRect().width / layer.offsetWidth || 1;
  const badges = [...byLabel].map(([label, { x, y }]) => {
    const badge = make(styles.badge);
    badge.setAttribute('aria-hidden', 'true');
    badge.append(...[...label].map((letter) => make('', letter)));
    badge.style.left = `${Math.max(0, x / scale - 2)}px`;
    badge.style.top = `${Math.max(0, y / scale - 4)}px`;
    return { label, badge };
  });
  const hint = make(styles.hint, t('Gõ chữ trên nhãn để tới đó, Esc để thôi'));
  hint.setAttribute('role', 'status');
  layer.append(...badges.map(({ badge }) => badge), hint);

  // Con trỏ còn nằm trong ô chữ thì bộ gõ nhận phím trước cả app.
  const from = document.activeElement;
  const isTyping =
    from instanceof HTMLElement && from.matches('input, textarea, [contenteditable]');
  if (isTyping) from.blur();

  let typed = '';
  const end = (back: boolean) => {
    stop?.();
    if (back && isTyping) from.focus();
  };
  const press = (event: KeyboardEvent) => {
    if (['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(event.key)) return;
    // Phím tắt thì vẫn làm việc của nó, chỉ cất nhãn đi.
    if (event.metaKey || event.ctrlKey || event.altKey) return end(!event.defaultPrevented);
    event.preventDefault();
    event.stopImmediatePropagation();
    const letter = event.key === 'Escape' ? null : letterOf(event);
    typed += letter ?? '';
    const target = byLabel.get(typed);
    if (letter && target) {
      end(false);
      goTo(target);
      return;
    }
    const isStart = badges.some(({ label }) => label.startsWith(typed));
    if (!letter || !isStart) return end(true);
    for (const { label, badge } of badges) {
      badge.hidden = !label.startsWith(typed);
      [...badge.children].forEach((child, at) => {
        child.toggleAttribute('data-typed', at < typed.length);
      });
    }
  };
  const leave = () => end(false);
  window.addEventListener('keydown', press, { capture: true });
  for (const kind of ['pointerdown', 'wheel', 'resize', 'blur']) {
    window.addEventListener(kind, leave);
  }
  stop = () => {
    stop = null;
    layer.remove();
    window.removeEventListener('keydown', press, { capture: true });
    for (const kind of ['pointerdown', 'wheel', 'resize', 'blur']) {
      window.removeEventListener(kind, leave);
    }
  };
}
