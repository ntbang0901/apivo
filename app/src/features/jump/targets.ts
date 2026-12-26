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
/** Nút đóng nằm trong tab thì bỏ qua: hàng tab nào cũng đầy chúng, mà đa số chỉ hiện khi rê chuột. */
const OUT =
  ':disabled, [aria-disabled="true"], [inert] *, [aria-hidden="true"], [aria-hidden="true"] *, [role="tab"] button';

export interface Target {
  element: HTMLElement;
  /** Bấm vào đây là để gõ chữ, không phải để làm một việc. */
  isText: boolean;
  /** Góc trên bên trái, theo khung nhìn. */
  x: number;
  y: number;
}

const isTextField = (element: Element) =>
  element.matches(TEXT) &&
  !element.matches('[type="checkbox"], [type="radio"], [type="file"], [type="range"], [readonly]');

/** Một điểm của phần tử mà mắt nhìn thấy, hay `null` khi nó bị che hoặc cuộn khuất. */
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
  // Thấy được góc trên bên trái thì nhãn nằm ngay ở góc cho dễ nhận.
  return at === 0 ? { x: box.left, y: box.top } : (points[at] ?? null);
}

/** Mọi chỗ bấm được hay gõ được đang nhìn thấy, theo thứ tự đọc. */
export function findTargets(root: ParentNode = document): Target[] {
  const found: (Target & { box: DOMRect })[] = [];
  for (const element of root.querySelectorAll<HTMLElement>(`${TEXT}, ${CLICK}`)) {
    if (element.matches(OUT)) continue;
    const box = element.getBoundingClientRect();
    if (box.width < 6 || box.height < 6) continue;
    // Nút chỉ hiện khi rê chuột tới thì mang nhãn cũng không ai biết nó là gì.
    if (element.checkVisibility?.({ opacityProperty: true, visibilityProperty: true }) === false) {
      continue;
    }
    const point = visiblePoint(element, box);
    if (!point) continue;
    const isText = isTextField(element);
    const outer = found.findLast((one) => one.element.contains(element));
    // Hai lớp của cùng một thứ thì chỉ cần một nhãn. Ô gõ chữ là lớp có ích hơn.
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
