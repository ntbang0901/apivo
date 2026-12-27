import type { EditorView } from '@codemirror/view';
import clsx from 'clsx';
import { FileWarning, Plus, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { MockDoc, MockHelper } from '@/engine/api';
import { call } from '@/engine/client';
import { useFormatting } from '@/features/parts/formatting';
import { FormatButton } from '@/features/parts/formatting/FormatButton';
import { jsdocTooltips } from '@/features/parts/jsdoc/tooltips';
import { mockCompletion } from '@/features/parts/scriptApi';
import { scriptLint } from '@/features/parts/scriptLint';
import { undoable } from '@/features/parts/undo';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { nameHint, needsLetter, scenarioName } from '../scenarios';
import { showCode, trySend, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import styles from './Code.module.css';
import { codeOf, helperFile, placeOfFile, scenarioFile, setHelpers, writeCode } from './files';
import { sendGutter } from './gutter';
import { InsertMenu } from './InsertMenu';
import { ReadOnlyFile } from './ReadOnlyFile';

const BLANK = "module.exports = (req, res) => {\n  res.end('');\n};\n";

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
  const isUnread = doc.scenarios.some(
    (one) => scenarioFile(one.name) === file && typeof one.code !== 'string',
  );
  const view = useRef<EditorView | null>(null);
  useFormatting(id, view, 'javascript');
  const extensions = useMemo(
    () => [
      sendGutter(
        (address) => t('Gọi thử {address}', { address }),
        (method, path) => void trySend(id, method, path),
      ),
      jsdocTooltips,
      // Trong mock không có lúc nào `pm.response` chưa tới, nên chỉ cần soát cú pháp.
      scriptLint('afterResponse'),
    ],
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
        helpers.some((one) => one.name.toLowerCase() === scenarioName(value))
          ? t('Đã có file tên này')
          : needsLetter(value),
      hint: (value) => nameHint(value, helperFile),
    });
    if (typed === null) return;
    const name = scenarioName(typed);
    setHelpers(id, [...helpers, { name, code: 'module.exports = {};\n' }]);
    showCode(id, helperFile(name));
  };

  const removeHelper = (gone: MockHelper) => {
    const isGone = (one: MockHelper) => one.name === gone.name;
    setHelpers(
      id,
      helpers.filter((one) => !isGone(one)),
    );
    undoable(t('Đã xóa file {name}', { name: helperFile(gone.name) }), () =>
      editDoc<'mock'>(id, ({ helpers: now }) =>
        now?.some(isGone) ? {} : { helpers: [...(now ?? []), gone] },
      ),
    );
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
                onClick={() => removeHelper(one)}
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
        <ReadOnlyFile file={data} />
      ) : (
        <div className={styles.main}>
          <div className={styles.bar}>
            <code className={clsx(styles.name, 'selectable')}>{file}</code>
            {!isUnread && (
              <>
                <FormatButton id={id} />
                <InsertMenu insert={insert} />
              </>
            )}
          </div>
          {isUnread ? (
            <EmptyState
              icon={FileWarning}
              title={t('Chưa đọc được {file}', { file })}
              actions={
                <Button size="sm" onClick={() => writeCode(id, file, BLANK)}>
                  {t('Viết lại từ đầu')}
                </Button>
              }
            >
              {t(
                'File không có trong thư mục của mock, không phải chữ UTF-8, hoặc là một symlink. App chưa đụng tới nó.',
              )}
            </EmptyState>
          ) : (
            <CodeEditor
              key={file}
              ref={view}
              label={t('Code của {file}', { file })}
              value={codeOf(doc, file) ?? ''}
              onChange={(code) => writeCode(id, file, code)}
              language="javascript"
              completions={mockCompletion}
              extensions={extensions}
              place={placeOfFile(doc, file)}
              stateKey={`${id} ${file}`}
              className={styles.editor}
            />
          )}
        </div>
      )}
    </div>
  );
}
