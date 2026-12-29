import { Component, Fragment, type ReactNode } from 'react';
import { goBack } from '@/state/held';

interface Props {
  /** Changing this draws everything inside from scratch. */
  by: string;
  children: ReactNode;
}

/**
 * The same screen comes back with other words in it, so position finds an element where text cannot. Counted
 * among siblings of one tag, because a mark next to a control may come or go with the change itself.
 */
type Place = string;

interface Before {
  focused: Place | null;
  scrolled: { place: Place; top: number; left: number }[];
}

function placeOf(element: Element): Place {
  const steps: string[] = [];
  for (let at: Element | null = element; at && at !== document.body; at = at.parentElement) {
    let number = 1;
    for (let other = at.previousElementSibling; other; other = other.previousElementSibling) {
      if (other.tagName === at.tagName) number += 1;
    }
    steps.unshift(`${at.tagName}:nth-of-type(${number})`);
  }
  return ['body', ...steps].join('>');
}

/** Some parts of the page are only drawn after others have been measured. */
const PATIENCE = 2000;

/** Acts on the element at `place` as soon as it is there, before anyone sees the page without it. */
function whenDrawn(place: Place, act: (element: HTMLElement) => void): void {
  const look = () => {
    const element = document.querySelector<HTMLElement>(place);
    if (!element) return false;
    drawn.disconnect();
    clearTimeout(timer);
    act(element);
    return true;
  };
  const drawn = new MutationObserver(look);
  const timer = setTimeout(() => drawn.disconnect(), PATIENCE);
  if (!look()) drawn.observe(document.body, { childList: true, subtree: true });
}

/** Parts just drawn may scroll to their selected row, as if they had only now been opened. */
const SETTLING = 400;

function hold(box: HTMLElement, spot: { top: number; left: number }): void {
  const over = new AbortController();
  const { signal } = over;
  goBack(box, spot);
  // A scroll event arrives before painting, so the wrong place is never seen.
  box.addEventListener('scroll', () => goBack(box, spot), { signal });
  for (const byUser of ['wheel', 'pointerdown', 'keydown']) {
    window.addEventListener(byUser, () => over.abort(), { signal, capture: true });
  }
  setTimeout(() => over.abort(), SETTLING);
}

/** Text is taken while drawing, so a new language means a new page. This one looks as it was left. */
export class Redrawn extends Component<Props, object, Before | null> {
  override getSnapshotBeforeUpdate({ by }: Props): Before | null {
    if (by === this.props.by) return null;
    const focused = document.activeElement;
    return {
      focused: focused && focused !== document.body ? placeOf(focused) : null,
      scrolled: [...document.querySelectorAll('body *')]
        .filter(({ scrollTop, scrollLeft }) => scrollTop || scrollLeft)
        .map((box) => ({ place: placeOf(box), top: box.scrollTop, left: box.scrollLeft })),
    };
  }

  override componentDidUpdate(_: Props, _state: object, before: Before | null) {
    if (!before) return;
    for (const { place, ...spot } of before.scrolled) {
      whenDrawn(place, (box) => hold(box, spot));
    }
    if (!before.focused) return;
    whenDrawn(before.focused, (element) => {
      // A dialog redrawn with the page puts the focus where it belongs, and the user may be faster.
      if (document.activeElement === document.body) element.focus({ preventScroll: true });
    });
  }

  override render() {
    return <Fragment key={this.props.by}>{this.props.children}</Fragment>;
  }
}
