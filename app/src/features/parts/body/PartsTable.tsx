import { Download, File as FileIcon, FolderOpen, X } from 'lucide-react';
import { useRef } from 'react';
import { pasteIntoName } from '@/editor/bulk';
import { PlacedInput, useRevealMark } from '@/editor/place';
import { useRows } from '@/editor/rows';
import { Cell, Table, TableRow } from '@/editor/Table';
import { TableSection } from '@/editor/TableSection';
import { VariableField } from '@/editor/VariableField';
import type { Field, PartDoc, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { blankPart } from '@/state/blank';
import { IconButton } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { headerValues } from '../headerNames';
import { partsAsText } from './bulkParts';
import { saveEmbedded } from './embedded';
import { fileName } from './files';
import styles from './PartsTable.module.css';
import { usePickFiles } from './pick';

/** Address of the table in the request document. */
const PLACE = '/body/parts';

interface Props {
  parts: PartDoc[];
  onChange: (parts: PartDoc[]) => void;
  variables: VisibleVariable[];
}

/** The parts of `multipart/form-data`. Each part is text or one or more files. */
export function PartsTable(props: Props) {
  const { parts, onChange, variables } = props;
  return (
    <TableSection
      label="form-data"
      untitled
      rows={parts}
      onChange={onChange}
      variables={variables}
      format={partsAsText}
      place={PLACE}
    >
      <Rows {...props} />
    </TableSection>
  );
}

const asPart = ({ value, ...field }: Field) => blankPart({ ...field, value: value ?? '' });

const isEmpty = ({ value, files, content, description }: PartDoc) =>
  !value && !files.length && !content && !description;

function Rows({ parts, onChange, variables }: Props) {
  const { list, update, remove, insert, move } = useRows({
    rows: parts,
    onChange,
    blank: blankPart,
  });
  const columns = [t('Key'), t('Value'), 'Content-Type', t('Description')];
  const on = parts.filter((part) => part.enabled).length;
  const all = parts.length > 0 && {
    checked: on === parts.length,
    mixed: on > 0 && on < parts.length,
    onToggle: (enabled: boolean) => onChange(parts.map((part) => ({ ...part, enabled }))),
  };
  return (
    <Table label="form-data" columns={columns} onMove={move} all={all || undefined}>
      {list.map(({ key, row, extra }, index) => {
        const number = index + 1;
        const place = `${PLACE}/${index}`;
        const change = (some: Partial<PartDoc>) => update(index, some);
        return (
          <TableRow
            key={key}
            index={index}
            extra={extra}
            name={row.name}
            enabled={row.enabled}
            onToggle={(enabled) => change({ enabled })}
            onRemove={() => remove(index)}
          >
            <Cell className={styles.name}>
              <VariableField
                plain
                label={t('Name, row {row}', { row: number })}
                place={`${place}/name`}
                value={row.name}
                onChange={(name) => change({ name })}
                variables={variables}
                placeholder={extra ? t('Key') : undefined}
                dim={!row.enabled}
                onPasteText={(text) =>
                  !row.name &&
                  pasteIntoName(text, {
                    insert: (added) => insert(index, added.map(asPart), isEmpty(row)),
                    keep: (name) => change({ name }),
                  })
                }
              />
              <Select
                plain
                size="sm"
                label={t('Type, row {row}', { row: number })}
                value={row.type}
                options={[
                  { value: 'text', label: t('Text') },
                  { value: 'file', label: t('File') },
                ]}
                onChange={(type) => change({ type })}
              />
            </Cell>
            <Cell>
              {row.type === 'file' ? (
                <Files part={row} place={place} onChange={change} />
              ) : (
                <VariableField
                  plain
                  multiline
                  label={t('Value, row {row}', { row: number })}
                  place={`${place}/value`}
                  value={row.value}
                  onChange={(value) => change({ value })}
                  variables={variables}
                  placeholder={extra ? t('Value') : undefined}
                  dim={!row.enabled}
                />
              )}
            </Cell>
            <Cell>
              <VariableField
                plain
                label={t('Content-Type, row {row}', { row: number })}
                place={`${place}/contentType`}
                value={row.contentType}
                onChange={(contentType) => change({ contentType })}
                variables={variables}
                suggestions={headerValues('content-type')}
                placeholder={extra ? undefined : t('Automatic')}
                dim={!row.enabled}
              />
            </Cell>
            <Cell>
              <PlacedInput
                place={`${place}/description`}
                className={styles.description}
                aria-label={t('Description, row {row}', { row: number })}
                value={row.description}
                placeholder={extra ? t('Description') : undefined}
                onChange={(event) => change({ description: event.target.value })}
              />
            </Cell>
          </TableRow>
        );
      })}
    </Table>
  );
}

interface FilesProps {
  part: PartDoc;
  place: string;
  onChange: (some: Partial<PartDoc>) => void;
}

function Files({ part, place, onChange }: FilesProps) {
  const pick = usePickFiles();
  const sentAs = useRef<HTMLSpanElement>(null);
  useRevealMark(`${place}/fileName`, sentAs);
  const { files } = part;
  const content = files.length ? '' : part.content;
  return (
    <div className={styles.files}>
      {files.map((file, index) => (
        <Chosen
          key={file}
          name={fileName(file)}
          title={file}
          place={`${place}/files/${index}`}
          onRemove={() => onChange({ files: files.filter((one) => one !== file) })}
        />
      ))}
      {content && (
        <Chosen
          name={part.fileName || t('Untitled')}
          title={t("The file's content is stored in the collection, not read from this machine")}
          place={`${place}/fileName`}
          size={sizeOfBase64(content)}
          onSave={() => {
            void saveEmbedded(fileName(part.fileName) || fileName(part.name) || 'file', content);
          }}
          onRemove={() => onChange({ content: '' })}
        />
      )}
      <IconButton
        label={t('Choose a file…')}
        icon={FolderOpen}
        size="sm"
        onClick={async () => {
          const added = await pick(true);
          if (added.length) onChange({ files: [...new Set([...files, ...added])], content: '' });
        }}
      />
      {!files.length && !content && <span className={styles.empty}>{t('No file chosen')}</span>}
      {part.fileName && !content && (
        <span ref={sentAs} className={styles.empty}>
          {t('sent as {name}', { name: part.fileName })}
        </span>
      )}
    </div>
  );
}

const sizeOfBase64 = (text: string) => Math.floor((text.replace(/[\s=]/g, '').length * 3) / 4);

interface ChosenProps {
  name: string;
  title: string;
  place: string;
  size?: number;
  onSave?: () => void;
  onRemove: () => void;
}

function Chosen({ name, title, place, size, onSave, onRemove }: ChosenProps) {
  const box = useRef<HTMLSpanElement>(null);
  useRevealMark(place, box);
  return (
    <span ref={box} className={styles.file} title={title}>
      <FileIcon size={12} aria-hidden />
      <span className={styles.fileName}>{name}</span>
      {size !== undefined && <span className={styles.size}>{formatBytes(size)}</span>}
      {onSave && (
        <button
          type="button"
          title={t('Save the file to this machine')}
          aria-label={t('Save file {name} to this machine', { name })}
          onClick={onSave}
        >
          <Download size={11} aria-hidden />
        </button>
      )}
      <button type="button" aria-label={t('Remove file {name}', { name })} onClick={onRemove}>
        <X size={11} aria-hidden />
      </button>
    </span>
  );
}
