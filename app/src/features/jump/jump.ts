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

/** Shows labels beside everything clickable or typable, then waits for a label. Calling again hides them. */
export function toggleJump(): void {
  if (stop) stop();
  else start();
}

function start(): void {
  const targets = findTargets();
  if (targets.length === 0) return;
  const labels = makeLabels(targets.length);
  // Single-letter labels go to text inputs and primary buttons, the most common destinations.
  const rank = ({ element, isText }: Target) =>
    isText || element.matches('[data-primary], [type="submit"]') ? 0 : 1;
  const byLabel = new Map(
    targets.toSorted((a, b) => rank(a) - rank(b)).map((target, at) => [labels[at] ?? '', target]),
  );

  const layer = make(styles.layer ?? '');
  layer.dataset.jump = '';
  document.body.append(layer);
  // With a zoomed interface one CSS unit is no longer one viewport point.
  const scale = layer.getBoundingClientRect().width / layer.offsetWidth || 1;
  const badges = [...byLabel].map(([label, { x, y }]) => {
    const badge = make(styles.badge);
    badge.setAttribute('aria-hidden', 'true');
    badge.append(...[...label].map((letter) => make('', letter)));
    badge.style.left = `${Math.max(0, x / scale - 2)}px`;
    badge.style.top = `${Math.max(0, y / scale - 4)}px`;
    return { label, badge };
  });
  const hint = make(styles.hint, t('Type a label to go there, Esc to cancel'));
  hint.setAttribute('role', 'status');
  layer.append(...badges.map(({ badge }) => badge), hint);

  // While the cursor is in a text field the input method gets keys before the app.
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
    // Shortcuts still do their job; they only hide the labels.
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
