import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { EditorSettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { NumberField, TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { Group, Line, SwitchLine } from '../Line';
import styles from './pages.module.css';

const SAMPLE = `{
  "id": 1204,
  "name": "Trần Thị Bưởi",
  "tags": ["{{group}}", null, true]
}
`;

type FlagKey = {
  [K in keyof EditorSettings]: EditorSettings[K] extends boolean ? K : never;
}[keyof EditorSettings];

export function EditorPage() {
  const editor = useSettings((settings) => settings.editor);
  const [sample, setSample] = useState(SAMPLE);
  const change = (some: Partial<EditorSettings>) =>
    changeSettings({ editor: { ...editor, ...some } });
  const flags: { key: FlagKey; label: string; hint?: string }[] = [
    { key: 'useTabs', label: t('Thụt dòng bằng ký tự Tab') },
    { key: 'wordWrap', label: t('Xuống dòng khi hết chỗ') },
    { key: 'lineNumbers', label: t('Hiện số dòng') },
    { key: 'closeBrackets', label: t('Tự đóng ngoặc và nháy') },
    {
      key: 'vim',
      label: t('Dùng phím của Vim'),
      hint: t('Chỉ trong các khung soạn nhiều dòng.'),
    },
  ];
  return (
    <>
      <Group>
        <Line title={t('Font chữ')} hint={t('Để trống là font chữ đều nét của hệ điều hành.')}>
          <TextField
            label={t('Font chữ')}
            showLabel={false}
            value={editor.fontFamily}
            placeholder="JetBrains Mono"
            onChange={(fontFamily) => change({ fontFamily })}
          />
        </Line>
        <Line title={t('Cỡ chữ')}>
          <NumberField
            label={t('Cỡ chữ')}
            showLabel={false}
            value={editor.fontSize}
            max={40}
            unit="px"
            onChange={(size) => change({ fontSize: size || 12 })}
          />
        </Line>
        <Line title={t('Mỗi cấp thụt vào')}>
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
        {flags.map(({ key, label, hint }) => (
          <SwitchLine key={key}>
            <Switch
              label={label}
              hint={hint}
              checked={editor[key]}
              onChange={(on) => change({ [key]: on })}
            />
          </SwitchLine>
        ))}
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
    </>
  );
}
