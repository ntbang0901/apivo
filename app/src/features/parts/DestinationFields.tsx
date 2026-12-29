import type { Places } from '@/engine/api';
import { t } from '@/i18n';
import { PlaceField, PlaceWaiting, TO_BE_MADE } from '@/shell/place/PlaceField';
import { useSession, workspaceTitle } from '@/state/session';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Field } from '@/ui/TextField';
import { useOtherWorkspaces } from './otherWorkspaces';

/** Where an item will be put, possibly in another workspace. */
export interface Destination {
  /** The receiving workspace's folder. */
  path: string | null;
  parent: string | null;
  /** The name of the collection to be created in the other workspace. */
  made: string | null;
}

/** The destination part of the engine call. */
export function placeOf({ parent, made }: Destination) {
  if (parent === TO_BE_MADE) return made ? { newCollection: made } : {};
  return parent ? { place: { parent } } : {};
}

interface Props {
  value: Destination;
  onChange: (value: Destination) => void;
  /** Collections and environments live at the top level, so only the workspace has to be chosen. */
  isRoot: boolean;
  /** Leaves the open workspace out of the list. */
  hideHere?: boolean;
  /** Destinations in another workspace. `null` until read. */
  places: Places | null;
  problem: string | null;
  /** Items that cannot be chosen as a destination. */
  without?: string[];
}

/** Choose a workspace, then a collection or folder in it. */
export function DestinationFields({
  value,
  onChange,
  isRoot,
  hideHere = false,
  places,
  problem,
  without = [],
}: Props) {
  const workspace = useSession((state) => state.workspace);
  const others = useOtherWorkspaces();
  const { path, parent, made } = value;
  const isHere = path === workspace?.path;
  const choose = (parent: string | null) => onChange({ ...value, parent });
  if (hideHere && !others.length) {
    return (
      <Banner>{t('There is no other workspace yet. Create or open one, then come back.')}</Banner>
    );
  }
  return (
    <>
      <Field id="destination-workspace" label={t('Workspace')}>
        <Select
          id="destination-workspace"
          label={t('Workspace')}
          value={path}
          options={[
            ...(hideHere || !workspace
              ? []
              : [
                  {
                    value: workspace.path,
                    label: t('{name} (open)', { name: workspaceTitle(workspace) }),
                  },
                ]),
            ...others.map((one) => ({ value: one.path, label: one.name, description: one.path })),
          ]}
          onChange={(path) => onChange({ path, parent: null, made: null })}
        />
      </Field>
      {problem && <Banner kind="error">{problem}</Banner>}
      {!isRoot && (isHere || places) && (
        <PlaceField
          // In another workspace the search text and a half-typed name mean nothing.
          key={path}
          label={t('Put into')}
          value={parent}
          onChange={choose}
          without={isHere ? without : []}
          elsewhere={
            isHere || !places
              ? undefined
              : {
                  places,
                  made,
                  onMake: (made) => onChange({ ...value, made, parent: TO_BE_MADE }),
                }
          }
        />
      )}
      {!isRoot && !isHere && !places && !problem && <PlaceWaiting />}
    </>
  );
}
