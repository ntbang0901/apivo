const TEXT = 'input, textarea, .cm-content, [contenteditable="true"]';
const CLICK = [
  'button',
  'a[href]',
  'select',
  ...[
    'button',
    'link',
    'tab',
    'treeitem',
    'menuitem',
    'menuitemradio',
    'menuitemcheckbox',
    'option',
    'switch',
    'checkbox',
    'radio',
  ].map((role) => `[role="${role}"]`),
].join(', ');
/** Close buttons inside tabs are skipped: every tab row is full of them, mostly shown only on hover. */
const OUT =
  ':disabled, [aria-disabled="true"], [inert] *, [aria-hidden="true"], [aria-hidden="true"] *, [role="tab"] button';

export interface Target {
  element: HTMLElement;
  /** Clicking here is for typing text, not doing an action. */
  isText: boolean;
  /** Top left corner, in viewport terms. */
  x: number;
  y: number;
}

const isTextField = (element: Element) =>
  element.matches(TEXT) &&
  !element.matches('[type="checkbox"], [type="radio"], [type="file"], [type="range"], [readonly]');

/** A point of the element the eye can see, or `null` when covered or scrolled out of view. */
function visiblePoint(element: HTMLElement, box: DOMRect): { x: number; y: number } | null {
  const [near, below] = [Math.min(8, box.width / 2), Math.min(8, box.height / 2)];
  const middle = box.top + box.height / 2;
  const points = [
    { x: box.left + near, y: box.top + below },
    { x: box.left + near, y: middle },
    { x: box.left + box.width / 2, y: middle },
  ];
  const at = points.findIndex(({ x, y }) => {
    const hit = document.elementFromPoint(x, y);
    return hit !== null && (element.contains(hit) || hit.contains(element));
  });
  // If the top left corner is visible the label sits right there to be easy to find.
  return at === 0 ? { x: box.left, y: box.top } : (points[at] ?? null);
}

/** Every visible clickable or typable place, in reading order. */
export function findTargets(root: ParentNode = document): Target[] {
  const found: (Target & { box: DOMRect })[] = [];
  for (const element of root.querySelectorAll<HTMLElement>(`${TEXT}, ${CLICK}`)) {
    if (element.matches(OUT)) continue;
    const box = element.getBoundingClientRect();
    if (box.width < 6 || box.height < 6) continue;
    // A label on a button shown only on hover tells nobody what it is.
    if (element.checkVisibility?.({ opacityProperty: true, visibilityProperty: true }) === false) {
      continue;
    }
    const point = visiblePoint(element, box);
    if (!point) continue;
    const isText = isTextField(element);
    const outer = found.findLast((one) => one.element.contains(element));
    // Two layers of the same thing need one label. The text input is the more useful layer.
    if (outer && Math.abs(outer.box.left - box.left) < 6 && Math.abs(outer.box.top - box.top) < 6) {
      if (!isText) continue;
      found.splice(found.indexOf(outer), 1);
    }
    found.push({ element, isText, ...point, box });
  }
  return found.toSorted((a, b) => (Math.abs(a.y - b.y) > 8 ? a.y - b.y : a.x - b.x));
}

export function goTo({ element, isText }: Target): void {
  element.focus();
  if (!isText) element.click();
}
