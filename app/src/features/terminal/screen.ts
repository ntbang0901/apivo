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

/** `latest` là chữ cần tìm vừa đổi, nên tìm lại từ dòng dưới cùng. */
export type FindStep = 'latest' | 'older' | 'newer';

export interface Screen {
  /** Gắn vào trang, trả về hàm gỡ ra. Lúc không ở trên trang vẫn nhận chữ mới như thường. */
  mount: (parent: HTMLElement) => () => void;
  /** `replay` là vẽ lại chữ cũ, và câu hỏi của chương trình trong đó đã được trả lời từ trước. */
  write: (bytes: Uint8Array, replay: boolean) => Promise<void>;
  paste: (text: string) => void;
  /** Lời của app, không phải của shell. */
  note: (text: string) => void;
  reset: () => void;
  clear: () => void;
  /** `false` khi không thấy. */
  find: (text: string, step: FindStep) => boolean;
  selection: () => string;
  selectAll: () => void;
  /** Chưa ở trên trang thì đợi tới lúc được gắn vào. */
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
    // Nhiều chương trình tô màu cho nền đen, ở nền sáng sẽ không đọc được.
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
  // Bảng độ rộng mặc định quá cũ, emoji sẽ đè lên chữ đứng sau.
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
    // Khung đang thu về không thì đừng ép chữ thành một cột.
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

/** Bấm thường là để chọn chữ, nên phải giữ thêm phím mới mở, và rê chuột vào thì thấy địa chỉ thật. */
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
