import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { EditorSettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { NumberField, TextField } from '@/ui/TextField';
import { FlagLine, Group, Line } from '../Line';
import styles from './pages.module.css';

const SAMPLE = `{
  "id": 1204,
  "name": "Trần Thị Bưởi",
  "tags": ["{{group}}", null, true]
}
`;

export function EditorPage() {
  const editor = useSettings((settings) => settings.editor);
  const [sample, setSample] = useState(SAMPLE);
  const change = (some: Partial<EditorSettings>) =>
    changeSettings({ editor: { ...editor, ...some } });
  return (
    <div data-wide className={styles.beside}>
      <Group>
        <Line of="editor.fontFamily" hint={t('Để trống là font chữ đều nét của hệ điều hành.')}>
          <TextField
            label={t('Font chữ')}
            showLabel={false}
            value={editor.fontFamily}
            placeholder="JetBrains Mono"
            onChange={(fontFamily) => change({ fontFamily })}
          />
        </Line>
        <Line of="editor.fontSize">
          <NumberField
            label={t('Cỡ chữ')}
            showLabel={false}
            value={editor.fontSize}
            min={6}
            max={40}
            unit="px"
            onChange={(size) => change({ fontSize: size || 12 })}
          />
        </Line>
        <Line of="editor.indent">
          <Select
            label={t('Mỗi cấp thụt vào')}
            value={editor.indent}
            options={[2, 3, 4, 8].map((value) => ({
              value,
              label: t('{count} dấu cách', { count: value }),
            }))}
            onChange={(indent) => change({ indent })}
          />
        </Line>
        <FlagLine of="editor.useTabs" />
        <FlagLine of="editor.wordWrap" />
        <FlagLine of="editor.lineNumbers" />
        <FlagLine of="editor.closeBrackets" />
        <FlagLine of="editor.closeQuotes" />
        <FlagLine of="editor.variableSuggestions" />
        <FlagLine of="editor.vim" hint={t('Chỉ trong các khung soạn nhiều dòng.')} />
      </Group>
      <Group title={t('Xem thử')}>
        <CodeEditor
          label={t('Xem thử')}
          value={sample}
          onChange={setSample}
          language="json"
          className={styles.sample ?? ''}
        />
      </Group>
    </div>
  );
}
