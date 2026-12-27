import type { EditorView } from '@codemirror/view';
import clsx from 'clsx';
import { FolderOpen, Plus, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { MockDoc, MockFile } from '@/engine/api';
import { call } from '@/engine/client';
import { useFormatting } from '@/features/parts/formatting';
import { FormatButton } from '@/features/parts/formatting/FormatButton';
import { mockCompletion } from '@/features/parts/scriptApi';
import { undoable } from '@/features/parts/undo';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { scenarioName } from '../scenarios';
import { showCode, trySend, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import styles from './Code.module.css';
import { codeOf, helperFile, scenarioFile, setHelpers, writeCode } from './files';
import { sendGutter } from './gutter';
import { InsertMenu } from './InsertMenu';

export function CodeSection({ id, doc }: { id: string; doc: MockDoc }) {
  const running = useRunningMock(id);
  const chosen = useMocks(({ files }) => files[id]);
  const line = useMocks(({ line }) => (line?.mock === id ? line : null));
  const version = useVersion('itemsChanged', 'resync');
  const { value: beside } = useRefreshed(`${id} ${version}`, () =>
    call('mock.files', { mock: id }),
  );
  const helpers = doc.helpers ?? [];
  const fallback = doc.scenarios.find((one) => one.default) ?? doc.scenarios[0];
  const data = beside?.find((one) => one.name === chosen);
  const file =
    chosen && (data || codeOf(doc, chosen) !== undefined)
      ? chosen
      : scenarioFile(fallback?.name ?? 'default');
  const view = useRef<EditorView | null>(null);
  useFormatting(id, view, 'javascript');
  const gutter = useMemo(
    () =>
      sendGutter(
        (address) => t('Gọi thử {address}', { address }),
        (method, path) => void trySend(id, method, path),
      ),
    [id],
  );

  useEffect(() => {
    const now = view.current;
    if (!now || !line) return;
    const at = now.state.doc.line(Math.min(Math.max(line.line, 1), now.state.doc.lines));
    now.dispatch({ selection: { anchor: at.from, head: at.to }, scrollIntoView: true });
    now.focus();
    // Chỉ tới một lần: quay lại mục này không nhảy về chỗ cũ.
    useMocks.setState({ line: null });
  }, [line]);

  const insert = (code: string) => {
    const editor = view.current;
    if (!editor) return;
    const { from, to } = editor.state.selection.main;
    editor.dispatch({
      changes: { from, to, insert: code },
      selection: { anchor: from + code.length },
      scrollIntoView: true,
    });
    editor.focus();
  };

  const addHelper = async () => {
    const typed = await ask({
      title: t('File dùng chung mới'),
      label: t('Tên file trong lib'),
      placeholder: 'tinh-tien',
      submitLabel: t('Thêm'),
      check: (value) =>
        helpers.some((one) => one.name === scenarioName(value)) ? t('Đã có file tên này') : null,
    });
    const name = typed === null ? '' : scenarioName(typed);
    if (!name) return;
    setHelpers(id, [...helpers, { name, code: 'module.exports = {};\n' }]);
    showCode(id, helperFile(name));
  };

  const removeHelper = (name: string) => {
    setHelpers(
      id,
      helpers.filter((one) => one.name !== name),
    );
    undoable(t('Đã xóa file {name}', { name: helperFile(name) }), () => setHelpers(id, helpers));
  };

  const item = (name: string, badge?: string) => (
    <button
      type="button"
      className={styles.file}
      aria-current={name === file || undefined}
      onClick={() => showCode(id, name)}
    >
      <span className={styles.name} title={name}>
        {name}
      </span>
      {badge && <Badge>{badge}</Badge>}
    </button>
  );

  return (
    <div className={styles.layout}>
      <nav className={styles.side} aria-label={t('File của mock')}>
        <h3 className={styles.group}>{t('Kịch bản§nhiều')}</h3>
        <ul>
          {doc.scenarios.map((one) => (
            <li key={one.name}>
              {item(
                scenarioFile(one.name),
                running && running.scenario === one.name && doc.scenarios.length > 1
                  ? t('Đang dùng')
                  : undefined,
              )}
            </li>
          ))}
        </ul>
        <h3 className={styles.group}>{t('Dùng chung')}</h3>
        <ul>
          {helpers.map((one) => (
            <li key={one.name} className={styles.removable}>
              {item(helperFile(one.name))}
              <IconButton
                label={t('Xóa file {name}', { name: helperFile(one.name) })}
                icon={Trash2}
                size="sm"
                onClick={() => removeHelper(one.name)}
              />
            </li>
          ))}
        </ul>
        <Button size="sm" variant="ghost" icon={Plus} onClick={() => void addHelper()}>
          {t('Thêm file')}
        </Button>
        {Boolean(beside?.length) && (
          <>
            <h3 className={styles.group}>{t('Chỉ đọc')}</h3>
            <ul>
              {beside?.map((one) => (
                <li key={one.name}>{item(one.name)}</li>
              ))}
            </ul>
          </>
        )}
      </nav>
      {data ? (
        <ReadOnly file={data} />
      ) : (
        <div className={styles.main}>
          <div className={styles.bar}>
            <code className={clsx(styles.name, 'selectable')}>{file}</code>
            <FormatButton id={id} />
            <InsertMenu insert={insert} />
          </div>
          <CodeEditor
            key={file}
            ref={view}
            label={t('Code của {file}', { file })}
            value={codeOf(doc, file) ?? ''}
            onChange={(code) => writeCode(id, file, code)}
            language="javascript"
            completions={mockCompletion}
            extensions={gutter}
            stateKey={`${id} ${file}`}
            className={styles.editor}
          />
        </div>
      )}
    </div>
  );
}

/** Dữ liệu và code dùng chung giữa các mock thì sửa bằng editor ngoài. */
function ReadOnly({ file }: { file: MockFile }) {
  return (
    <div className={styles.main}>
      <div className={styles.bar}>
        <code className={clsx(styles.name, 'selectable')}>{file.name}</code>
        <span className={styles.size}>{formatBytes(file.size)}</span>
        <Button size="sm" icon={FolderOpen} onClick={() => void platform.reveal(file.path)}>
          {t('Mở thư mục chứa file')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t('App chỉ cho xem file này. Sửa bằng editor của bạn, mock đọc lại ngay.')}
      </p>
      {file.text === null ? (
        <p className={styles.hint}>{t('File này không phải chữ.')}</p>
      ) : (
        <CodeEditor
          key={file.name}
          label={t('Nội dung của {file}', { file: file.name })}
          value={file.text}
          language={file.name.endsWith('.js') ? 'javascript' : 'text'}
          className={styles.editor}
        />
      )}
    </div>
  );
}
