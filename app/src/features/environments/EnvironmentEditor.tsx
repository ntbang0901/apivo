import { Check, CircleOff } from 'lucide-react';
import { PlacedTextField } from '@/editor/place';
import type { EnvironmentDoc } from '@/engine/api';
import { EditorHead } from '@/features/parts/EditorHead';
import { VariablesEditor } from '@/features/parts/VariablesEditor';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { Parts } from '@/shell/Parts';
import { editDoc, useDoc } from '@/state/docs';
import { GLOBALS, useTree } from '@/state/tree';
import { chooseEnvironment, useActiveEnvironment, useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import { ColorPicker } from './ColorPicker';
import styles from './EnvironmentEditor.module.css';
import { InheritedVariables } from './InheritedVariables';

const change = (id: string, some: Partial<EnvironmentDoc>) => editDoc<'environment'>(id, some);

/** The editor of an environment, and of global variables since they share a file format. */
export function EnvironmentEditor({ id }: { id: string }) {
  const doc = useDoc<'environment'>(id);
  const variables = useVariables(null, id === GLOBALS ? null : id);
  if (!doc) return null;
  const isGlobals = id === GLOBALS;
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<ItemIcon node={{ id, kind: 'environment', method: null, color: doc.color }} />}
        label={t('Environment name')}
        onRename={isGlobals ? undefined : (name) => change(id, { name })}
      >
        {!isGlobals && <UseButton id={id} />}
      </EditorHead>
      <div className={styles.page}>
        <Parts of="editorNotices" id={id} />
        {isGlobals ? (
          <p className={styles.about}>
            {t(
              'Every request in the workspace can use these variables. A variable with the same name in a collection or environment wins.',
            )}
          </p>
        ) : (
          <Facts id={id} doc={doc} />
        )}
        <Parts of="environmentFacts" id={id} />
        <VariablesEditor
          scope={id}
          rows={doc.variables}
          onChange={(rows) => change(id, { variables: rows })}
          variables={variables}
        />
        {doc.extends && (
          <InheritedVariables
            from={doc.extends}
            rows={doc.variables}
            onChange={(rows) => change(id, { variables: rows })}
          />
        )}
      </div>
    </div>
  );
}

function UseButton({ id }: { id: string }) {
  const used = useActiveEnvironment() === id;
  return (
    <Button
      size="sm"
      icon={used ? CircleOff : Check}
      onClick={() => chooseEnvironment(used ? null : id)}
    >
      {used ? t('Stop using') : t('Use this environment')}
    </Button>
  );
}

function Facts({ id, doc }: { id: string; doc: EnvironmentDoc }) {
  const { environments, nodes } = useTree();
  const others = environments.filter((other) => other !== id);
  return (
    <div className={styles.facts}>
      <div className={styles.fact}>
        <span className={styles.label}>{t('Color')}</span>
        <ColorPicker value={doc.color} onChange={(color) => change(id, { color })} />
      </div>
      {(others.length > 0 || doc.extends) && (
        <div className={styles.fact}>
          <span className={styles.label}>{t('Take more variables from')}</span>
          <Select<string | null>
            label={t('Take more variables from')}
            value={doc.extends}
            options={[
              { value: null, label: t('None') },
              ...others.map((other) => ({ value: other, label: nodes[other]?.name ?? other })),
            ]}
            onChange={(base) => change(id, { extends: base })}
          />
        </div>
      )}
      <div className={styles.careful}>
        <Checkbox
          label={t('Production environment, handle with care')}
          checked={doc.careful}
          onChange={(careful) => change(id, { careful })}
        />
        {doc.careful && (
          <>
            <Checkbox
              label={t('Ask before sending a request that may change data')}
              checked={doc.confirmChanges}
              onChange={(confirmChanges) => change(id, { confirmChanges })}
            />
            <p className={styles.note}>
              {t('Running a whole collection in this environment always asks first.')}
            </p>
          </>
        )}
      </div>
      <div className={styles.description}>
        <PlacedTextField
          place="/description"
          label={t('Description')}
          value={doc.description}
          placeholder={t('For example: staging server, data is wiped every night')}
          onChange={(description) => change(id, { description })}
        />
      </div>
    </div>
  );
}
