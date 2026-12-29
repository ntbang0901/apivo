import '@xterm/xterm/css/xterm.css';
import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { Terminal } from '@xterm/xterm';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { onMac, pressedKeys } from '@/shell/shortcuts';
import { toastError } from '@/ui/toast';
import { LINE_KEYS } from './keys';
import { findMarks, look, onLookChange } from './look';

export interface Size {
  cols: number;
  rows: number;
}

/** `latest` means the searched text just changed, so search again from the bottom line. */
export type FindStep = 'latest' | 'older' | 'newer';

export interface Screen {
  /** Attaches to the page and returns the detach function. While off the page it still takes new text. */
  mount: (parent: HTMLElement) => () => void;
  /** `replay` redraws old text, whose program queries were already answered. */
  write: (bytes: Uint8Array, replay: boolean) => Promise<void>;
  paste: (text: string) => void;
  /** The app's words, not the shell's. */
  note: (text: string) => void;
  reset: () => void;
  clear: () => void;
  /** `false` when not found. */
  find: (text: string, step: FindStep) => boolean;
  selection: () => string;
  selectAll: () => void;
  /** Not on the page yet, so wait until attached. */
  focus: () => void;
  hasFocus: () => boolean;
  dispose: () => void;
}

interface Hooks {
  onType: (text: string) => void;
  onResize: (size: Size) => void;
}

const YELLOW = '\x1b[33m';
const PLAIN = '\x1b[0m';

export function createScreen({ onType, onResize }: Hooks): Screen {
  const host = document.createElement('div');
  host.style.height = '100%';
  const links = linksOf(host);
  const terminal = new Terminal({
    allowProposedApi: true,
    cursorBlink: true,
    scrollback: 10_000,
    lineHeight: 1.2,
    // Many programs color for a black background, unreadable on a light one.
    minimumContrastRatio: 4.5,
    linkHandler: links,
    ...look(),
  });
  const fit = new FitAddon();
  const search = new SearchAddon();
  terminal.loadAddon(fit);
  terminal.loadAddon(search);
  terminal.loadAddon(new Unicode11Addon());
  terminal.loadAddon(new WebLinksAddon(links.activate, links));
  // The default width table is too old; emoji would cover the text after them.
  terminal.unicode.activeVersion = '11';

  let isReplaying = false;
  let wantsFocus = false;
  terminal.onData((text) => {
    if (!isReplaying) onType(text);
  });
  terminal.onResize(onResize);
  terminal.attachCustomKeyEventHandler((event) => {
    const text = LINE_KEYS[pressedKeys(event) ?? ''];
    if (!text) return true;
    event.preventDefault();
    if (event.type === 'keydown') terminal.input(text);
    return false;
  });
  const fitToPage = () => {
    // While the pane is shrinking to nothing, do not squeeze text into one column.
    if (host.isConnected && host.clientHeight) fit.fit();
  };
  const stopFollowing = onLookChange(() => {
    terminal.options = look();
    fitToPage();
  });

  return {
    mount(parent) {
      parent.append(host);
      if (!terminal.element) {
        terminal.open(host);
        terminal.textarea?.setAttribute('aria-label', t('Type a command in the terminal'));
      }
      fitToPage();
      const watcher = new ResizeObserver(fitToPage);
      watcher.observe(parent);
      if (wantsFocus) terminal.focus();
      wantsFocus = false;
      return () => {
        watcher.disconnect();
        host.remove();
      };
    },
    write: (bytes, replay) =>
      new Promise((resolve) => {
        isReplaying ||= replay;
        terminal.write(bytes, () => {
          isReplaying = false;
          resolve();
        });
      }),
    paste: (text) => terminal.paste(text),
    note: (text) => terminal.write(`\r\n${YELLOW}${text}${PLAIN}\r\n`),
    reset: () => terminal.reset(),
    clear: () => terminal.clear(),
    find(text, step) {
      if (step === 'latest') {
        search.clearDecorations();
        terminal.clearSelection();
      }
      if (!text) return true;
      return step === 'newer'
        ? search.findNext(text, findMarks())
        : search.findPrevious(text, findMarks());
    },
    selection: () => terminal.getSelection(),
    selectAll: () => terminal.selectAll(),
    focus() {
      if (host.isConnected) terminal.focus();
      else wantsFocus = true;
    },
    hasFocus: () => host.contains(document.activeElement),
    dispose() {
      stopFollowing();
      terminal.dispose();
      host.remove();
    },
  };
}

/** A plain click selects text, so opening needs a modifier, and hovering shows the real address. */
function linksOf(host: HTMLElement) {
  return {
    activate(event: MouseEvent, url: string) {
      if (!(onMac ? event.metaKey : event.ctrlKey)) return;
      platform.openExternal(url).catch((error) => toastError(t('Could not open the link'), error));
    },
    hover(_: MouseEvent, url: string) {
      host.title = onMac
        ? t('Hold ⌘ and click to open {url}', { url })
        : t('Hold Ctrl and click to open {url}', { url });
    },
    leave() {
      host.title = '';
    },
  };
}
