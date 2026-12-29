import { javascript } from '@codemirror/lang-javascript';
import { getOriginalDoc, unifiedMergeView } from '@codemirror/merge';
import { EditorState } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { useEffect, useRef, useState } from 'react';
import { codeLook } from '@/editor/look';
import { phrases } from '@/editor/phrases';
import { editorTheme } from '@/editor/theme';
import type { SyncChoice, SyncFile } from '@/engine/api';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Segmented } from '@/ui/Toggle';
import styles from './Merge.module.css';

/** The user picks each chunk of the new version. `undefined` when closed without saving. */
export const mergeCode = (files: SyncFile[]): Promise<SyncChoice | undefined> =>
  openDialog<SyncChoice>((close) => <MergeDialog files={files} close={close} />);

function control(type: 'accept' | 'reject', action: (event: MouseEvent) => void) {
  const button = document.createElement('button');
  button.type = 'button';
  button.name = type;
  button.textContent = type === 'accept' ? t('Use new') : t('Keep mine');
  button.onmousedown = action;
  // Enter and Space on a button only produce `click`.
  button.onclick = (event) => event.detail === 0 && action(event);
  return button;
}

/**
 * The pane's original is the current code, its text the new version. Taking a chunk puts it into the
 * original, so the result is the original: unchosen chunks stay the user's.
 */
function HunkView({ file, state }: { file: SyncFile; state: Map<string, EditorState> }) {
  const box = useRef<HTMLDivElement>(null);
  const look = codeLook(useSettings(({ editor }) => editor));
  useEffect(() => {
    if (!box.current) return;
    const extensions = [
      lineNumbers(),
      EditorView.lineWrapping,
      EditorState.readOnly.of(true),
      EditorView.contentAttributes.of({ 'aria-label': file.name }),
      javascript(),
      editorTheme,
      phrases(),
      unifiedMergeView({ original: file.current, mergeControls: control }),
    ];
    const view = new EditorView({
      parent: box.current,
      state: state.get(file.name) ?? EditorState.create({ doc: file.generated, extensions }),
    });
    return () => {
      state.set(file.name, view.state);
      view.destroy();
    };
  }, [file, state]);
  return <div ref={box} className={styles.view} style={look} />;
}

function MergeDialog({
  files,
  close,
}: {
  files: SyncFile[];
  close: (choice?: SyncChoice) => void;
}) {
  const changed = files.filter((one) => one.current !== one.generated);
  const [name, setName] = useState(changed[0]?.name ?? files[0]?.name ?? '');
  const [state] = useState(() => new Map<string, EditorState>());
  const shown = files.find((one) => one.name === name);
  const view = useRef<HTMLDivElement>(null);
  const [main, rest] = files;
  if (!main || !rest) return null;

  const take = () => {
    const result = (file: SyncFile) => {
      // The open pane has not saved its state yet.
      const open = view.current?.querySelector<HTMLElement>('.cm-editor');
      const live = file.name === name && open ? EditorView.findFromDOM(open)?.state : undefined;
      const known = live ?? state.get(file.name);
      return known ? getOriginalDoc(known).toString() : file.current;
    };
    close({ type: 'take', main: result(main), rest: result(rest) });
  };
  return (
    <Dialog
      title={t('The source changed')}
      description={t(
        "Red is your code, green is generated from the new source. Parts you don't choose keep your code.",
      )}
      size="lg"
      onClose={() => close()}
      onSubmit={take}
      submitLabel={t('Save code')}
      extra={
        <Button onClick={() => close({ type: 'take', main: main.generated, rest: rest.generated })}>
          {t('Use the whole new version')}
        </Button>
      }
    >
      {changed.length > 1 && (
        <Segmented
          label={t('File')}
          value={name}
          options={changed.map((one) => ({ value: one.name, label: one.name }))}
          onChange={setName}
        />
      )}
      <div ref={view}>{shown && <HunkView key={shown.name} file={shown} state={state} />}</div>
    </Dialog>
  );
}
