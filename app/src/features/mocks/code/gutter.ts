import { type Extension, RangeSet } from '@codemirror/state';
import { EditorView, GutterMarker, gutter } from '@codemirror/view';

const DECLARED = /^\s*\/\/\s*@endpoint\s+(\S+)\s+(\/\S*)/;

class Send extends GutterMarker {
  constructor(
    readonly label: string,
    readonly run: () => void,
  ) {
    super();
  }

  override eq(other: Send) {
    return other.label === this.label;
  }

  override toDOM() {
    const button = document.createElement('button');
    button.type = 'button';
    button.tabIndex = -1;
    button.title = this.label;
    button.textContent = '▷';
    button.onclick = this.run;
    return button;
  }
}

/**
 * The try button in the left margin of each `// @endpoint` line. Keyboard users have the button in the
 * Addresses section.
 */
export function sendGutter(
  label: (address: string) => string,
  send: (method: string, path: string) => void,
): Extension {
  return [
    gutter({
      class: 'cm-endpoints',
      lineMarker(view, block) {
        const found = DECLARED.exec(view.state.doc.lineAt(block.from).text);
        if (!found) return null;
        const [, method = '', path = ''] = found;
        const shown = method.toUpperCase();
        return new Send(label(`${shown} ${path}`), () => send(shown, path));
      },
      lineMarkerChange: (update) => update.docChanged,
      initialSpacer: () => new Send('', () => {}),
      markers: () => RangeSet.empty,
    }),
    EditorView.baseTheme({
      '.cm-endpoints button': {
        border: 'none',
        background: 'none',
        padding: '0 4px',
        cursor: 'pointer',
        color: 'var(--accent)',
        font: 'inherit',
      },
      '.cm-endpoints button[title=""]': { visibility: 'hidden' },
    }),
  ];
}
