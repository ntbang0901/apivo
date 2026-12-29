import type { Page } from '@playwright/test';

/** Basic accessibility failures on screen now, one sentence each. */
export function a11yProblems(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const problems: string[] = [];
    const shown = [...document.querySelectorAll<HTMLElement>('body *')].filter(
      (element) =>
        element.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
        !element.closest('[aria-hidden="true"], [data-jump]'),
    );
    const describe = (element: Element) =>
      `<${element.tagName.toLowerCase()} class="${element.className}"> trong "${
        element.closest('[aria-label]')?.getAttribute('aria-label') ?? ''
      }"`;
    const byIds = (element: Element, attribute: string) =>
      (element.getAttribute(attribute) ?? '').split(/\s+/).filter(Boolean);
    const nameOf = (element: HTMLElement): string => {
      const referred = byIds(element, 'aria-labelledby').map(
        (id) => document.getElementById(id)?.textContent ?? '',
      );
      const labels = 'labels' in element ? [...((element.labels as NodeList | null) ?? [])] : [];
      const wrapping = element.closest('label');
      return [
        element.getAttribute('aria-label'),
        ...referred,
        ...labels.map((label) => label.textContent),
        wrapping?.textContent,
        element.matches('input, textarea') ? '' : element.textContent,
        element.title,
      ]
        .join(' ')
        .trim();
    };

    const NAMED =
      'button, a[href], input:not([type="hidden"]), textarea, select, iframe, img:not([alt]), ' +
      ['tab', 'treeitem', 'menuitem', 'option', 'switch', 'checkbox', 'radio', 'combobox']
        .concat(['tablist', 'tree', 'listbox', 'dialog', 'radiogroup', 'textbox'])
        .map((role) => `[role="${role}"]`)
        .concat('[role="separator"][tabindex]')
        .join(', ');
    for (const element of shown) {
      if (element.matches(NAMED) && !nameOf(element))
        problems.push(`không tên: ${describe(element)}`);
      for (const attribute of ['aria-labelledby', 'aria-describedby']) {
        const missing = byIds(element, attribute).filter((id) => !document.getElementById(id));
        if (missing.length) problems.push(`${attribute} trỏ vào chỗ trống: ${describe(element)}`);
      }
    }

    const ids = [...document.querySelectorAll('[id]')].map(({ id }) => id);
    for (const id of new Set(ids.filter((id, at) => ids.indexOf(id) !== at))) {
      problems.push(`trùng id: ${id}`);
    }

    // Browsers return colors in many forms; drawing a pixel and reading it back turns any into numbers.
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 1;
    const pen = canvas.getContext('2d', { willReadFrequently: true }) as CanvasRenderingContext2D;
    const paint = (colors: string[]): number[] => {
      pen.clearRect(0, 0, 1, 1);
      for (const color of colors) {
        pen.fillStyle = color;
        pen.fillRect(0, 0, 1, 1);
      }
      return [...pen.getImageData(0, 0, 1, 1).data];
    };
    const light = (rgb: number[]) => {
      const [r = 0, g = 0, b = 0] = rgb.slice(0, 3).map((part) => {
        const value = part / 255;
        return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    for (const element of shown) {
      const hasText = [...element.childNodes].some(
        (node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim(),
      );
      if (!hasText || element.closest(':disabled, [data-disabled], [aria-disabled="true"], svg')) {
        continue;
      }
      const layers: string[] = [];
      let isFaded = false;
      for (let at: Element | null = element; at; at = at.parentElement) {
        const style = getComputedStyle(at);
        layers.unshift(style.backgroundColor);
        isFaded ||= Number(style.opacity) < 1;
      }
      const { color } = getComputedStyle(element);
      // Transparent text is the input layer lying on the real text layer.
      if (isFaded || paint([color])[3] === 0) continue;
      const [front, back] = [light(paint([...layers, color])), light(paint(layers))];
      const ratio = (Math.max(front, back) + 0.05) / (Math.min(front, back) + 0.05);
      if (ratio < 4.5) {
        const text = element.textContent?.trim().slice(0, 30);
        problems.push(`tương phản ${ratio.toFixed(2)}: "${text}" ${describe(element)}`);
      }
    }
    return [...new Set(problems)];
  });
}

/** The focused element, and whether it looks different from when unfocused. */
export function focusStop(page: Page): Promise<{ who: string; isVisible: boolean } | null> {
  return page.evaluate(() => {
    const element = document.activeElement;
    if (!(element instanceof HTMLElement) || element === document.body) return null;
    // Trees and lists keep focus on the outer frame, while the selected row is what lights up.
    const near = [...element.querySelectorAll<HTMLElement>('[aria-selected="true"]')];
    for (let at: HTMLElement | null = element; at && near.length < 6; at = at.parentElement) {
      near.push(at);
    }
    const look = () =>
      near
        .map((at) => {
          const { outline, borderColor, boxShadow, backgroundColor } = getComputedStyle(at);
          const { outlineStyle, outlineWidth } = getComputedStyle(at);
          const ring = outlineStyle === 'none' || outlineWidth === '0px' ? '' : outline;
          return [ring, borderColor, boxShadow, backgroundColor].join();
        })
        .join('|');
    // Mid color transition, reading at once still gives the old color.
    const still = document.head.appendChild(document.createElement('style'));
    still.textContent = '*{transition:none !important}';
    const focused = look();
    element.blur();
    const plain = look();
    element.focus();
    still.remove();
    const name = element.getAttribute('aria-label') ?? element.textContent?.trim().slice(0, 40);
    return {
      who: `${element.getAttribute('role') ?? element.tagName.toLowerCase()} "${name}"`,
      isVisible:
        focused !== plain &&
        element.checkVisibility({ opacityProperty: true, visibilityProperty: true }),
    };
  });
}
