import { isDialogOpen } from '@/ui/dialogs';

/** Mỗi khung tab là một vùng riêng, nên hai request cạnh nhau thì đi qua lại được. */
export const REGIONS = '[data-region], [data-tabset]';
const EDITOR = '[data-tabset]';
const FOCUSABLE = [
  '[role="tab"][aria-selected="true"]',
  '[role="tree"][tabindex="0"], [tabindex="0"]',
  'button:not(:disabled, [tabindex="-1"]), input:not(:disabled), textarea, a[href], .cm-content',
];

/** Chỗ đứng cuối cùng trong từng vùng, để quay lại là làm tiếp được ngay. */
const last = new WeakMap<Element, HTMLElement>();

const isShown = (element: Element) => element.getClientRects().length > 0;

function targetIn(region: Element): HTMLElement | undefined {
  const known = last.get(region);
  if (known?.isConnected && region.contains(known) && isShown(known)) return known;
  for (const selector of FOCUSABLE) {
    const found = [...region.querySelectorAll<HTMLElement>(selector)].find(isShown);
    if (found) return found;
  }
  return undefined;
}

const regionOf = (element: Element | null) => element?.closest(REGIONS) ?? null;

export function focusRegion(step: 1 | -1): void {
  const regions = [...document.querySelectorAll(REGIONS)].filter(targetIn);
  const now = regions.indexOf(regionOf(document.activeElement) as Element);
  const start = now < 0 && step < 0 ? 0 : now;
  const next = regions.at((start + step) % regions.length);
  if (next) targetIn(next)?.focus();
}

/** Đưa con trỏ tới nửa soạn hoặc nửa trả lời của tab đang dùng. */
export function focusHalf(half: 'request' | 'response'): void {
  const tabset = document.querySelector('[data-tabset-active]') ?? document.querySelector(EDITOR);
  const region = [...(tabset?.querySelectorAll(`[data-half="${half}"]`) ?? [])].find(isShown);
  if (region) targetIn(region)?.focus();
}

export function focusEditor(): void {
  const region =
    document.querySelector('[data-tabset-active]') ?? document.querySelector(EDITOR) ?? undefined;
  if (region) targetIn(region)?.focus();
}

const SKIPPED = 'button:not([tabindex]), a[href]:not([tabindex])';

/**
 * WebKit trên macOS bỏ qua nút và link khi bấm Tab, trừ khi người dùng bật Keyboard navigation
 * trong System Settings. Phần tử có `tabindex` ghi rõ thì không bị bỏ qua.
 */
export function reachButtonsByTab(): () => void {
  const mark = ({ key }: KeyboardEvent) => {
    if (key !== 'Tab') return;
    for (const element of document.querySelectorAll<HTMLElement>(SKIPPED)) element.tabIndex = 0;
  };
  window.addEventListener('keydown', mark, { capture: true });
  return () => window.removeEventListener('keydown', mark, { capture: true });
}

/** Đang ở ngoài phần soạn thảo mà bấm Esc thì về lại đó. */
export function watchRegions(): () => void {
  const note = ({ target }: FocusEvent) => {
    const region = regionOf(target as Element);
    if (region) last.set(region, target as HTMLElement);
    const half = (target as Element).closest?.('[data-half]');
    if (half) last.set(half, target as HTMLElement);
  };
  const leave = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
    const { activeElement } = document;
    // Nơi nhận phím đã tự đưa con trỏ đi chỗ khác, ví dụ từ ô tìm về lại terminal.
    if (activeElement !== event.target) return;
    const region = regionOf(activeElement);
    // Ô đang có chữ thì Esc là việc của ô đó, ví dụ xóa chữ đang lọc.
    const isTyping = activeElement instanceof HTMLInputElement && activeElement.value !== '';
    if (!region || region.matches(EDITOR) || isTyping || isDialogOpen()) return;
    event.preventDefault();
    focusEditor();
  };
  document.addEventListener('focusin', note);
  window.addEventListener('keydown', leave);
  return () => {
    document.removeEventListener('focusin', note);
    window.removeEventListener('keydown', leave);
  };
}
