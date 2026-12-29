import type { VariableDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useLocalValues, valueText } from '@/state/localValues';
import { attempt } from './items';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  scope: string;
  rows: VariableDoc[];
  onAdd: (row: VariableDoc) => void;
}

/**
 * Variables set by a script or the user that the file does not declare, so others loading the file will miss
 * them.
 */
export function LocalOnly({ scope, rows, onAdd }: Props) {
  const saved = useDocs(({ docs }) => docs[scope]?.saved?.doc);
  const inFile = saved && 'variables' in saved ? saved.variables : [];
  // A renamed but unsaved row still has its old name in the file.
  const declared = new Set([...rows, ...inFile].map(({ name }) => name));
  const list = useLocalValues(scope).filter(({ name, removed }) => !removed && !declared.has(name));
  if (!list.length) return null;
  const forget = (name: string) =>
    attempt(t("Couldn't clear the local value"), () => call('variables.forget', { scope, name }));
  const keep = ({ name, value, secret }: (typeof list)[number]) => {
    onAdd({ name, value: secret ? null : value, description: '', secret, enabled: true });
    if (!secret) void forget(name);
  };
  return (
    <ReadTable
      title={t('Only on this machine')}
      hint={t(
        "The file doesn't declare these. Anyone who gets the workspace through Git won't have them.",
      )}
    >
      {list.map((one) => (
        <ReadRow
          key={one.name}
          name={one.name}
          value={one.secret ? '••••••' : valueText(one.value)}
          note={
            <>
              <button type="button" onClick={() => keep(one)}>
                {one.secret ? t('Declare the name in the file') : t('Write to file')}
              </button>
              <button type="button" onClick={() => void forget(one.name)}>
                {t('Clear')}
              </button>
            </>
          }
        />
      ))}
    </ReadTable>
  );
}
