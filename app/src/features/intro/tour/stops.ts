import { t } from '@/i18n';
import { showArea, useFolding } from '@/shell/areas';
import { showPane } from '@/shell/layout';

export interface Stop {
  id: string;
  title: () => string;
  about: () => string;
  /** Opens this place if it is hidden. The returned function runs when leaving the stop. */
  prepare?: () => (() => void) | undefined;
  /** `null` when it is not on screen. */
  find: () => HTMLElement | null;
  /** Which side of the place the explanation stands. With no room it flips to the opposite side. */
  side: 'top' | 'right' | 'bottom';
}

/** Hidden tabs stay in the page, so only take what is visible. */
const visible = (selector: string): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>(selector)].find(
    (element) => element.checkVisibility?.({ visibilityProperty: true }) ?? true,
  ) ?? null;

/** Within the group in use, or the first visible one when none is selected. */
const inEditor = (selector: string): HTMLElement | null =>
  visible(`[data-tabset-active] ${selector}`) ?? visible(selector);

export const STOPS: Stop[] = [
  {
    id: 'sidebar',
    title: () => t('Sidebar'),
    about: () =>
      t(
        'Collections, environments and history live here. What you save is a file in the workspace.',
      ),
    prepare: () => {
      showArea('sidebar', 'collections');
      // In a narrow window this panel overlaps, and leaving it open would cover exactly the following stops.
      return () => useFolding.setState({ peek: null });
    },
    find: () => visible('[data-tour="sidebar"]'),
    side: 'right',
  },
  {
    id: 'address',
    title: () => t('URL bar and Send'),
    about: () =>
      t('Type a URL or paste a cURL command, then send. Params, headers and body are right below.'),
    find: () => inEditor('[data-address]')?.parentElement ?? null,
    side: 'bottom',
  },
  {
    id: 'environment',
    title: () => t('Environments'),
    about: () =>
      t(
        'Switch between dev, staging and production. {{host}} takes its value from the one you pick.',
      ),
    find: () => visible('[data-tour="environment"]'),
    side: 'bottom',
  },
  {
    id: 'response',
    title: () => t('Response'),
    about: () => t('Status, time, body and test results show up here.'),
    prepare: () => {
      showPane('both');
      return undefined;
    },
    find: () => inEditor('[data-half="response"]'),
    side: 'top',
  },
  {
    id: 'palette',
    title: () => t('Command palette'),
    about: () => t("Can't find something? Search requests, commands and settings here."),
    find: () => visible('[data-tour="palette"]'),
    side: 'bottom',
  },
];
