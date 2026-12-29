import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { inheritedAuth, useLevels, useParent } from '@/state/inherited';
import { Banner } from '@/ui/Notice';
import { authName, NO_AUTH } from '../parts/authKinds';
import { ItemFrame } from '../parts/frame/ItemFrame';
import { AddressBar } from './address/AddressBar';
import { GrpcAnswer } from './answer/GrpcAnswer';
import { useCalls } from './calls';
import { useDefinition } from './definitions';

/** Authorization types that can travel in gRPC metadata. */
const CARRIED = [NO_AUTH, 'apikey', 'basic', 'bearer', 'oauth2', 'jwt', 'asap'];

/** The editor of a gRPC call, with its result. */
export function GrpcEditor({ id }: { id: string }) {
  const isRunning = useCalls((state) => id in state.running);
  useDefinition(id);
  return (
    <ItemFrame
      id={id}
      address={<AddressBar id={id} />}
      underSections={(section) => (section === 'auth' ? <AuthNote id={id} /> : null)}
      answer={<GrpcAnswer id={id} />}
      busy={isRunning}
    />
  );
}

/** An authorization type that does not work with gRPC is pointed out on choosing, not at call time. */
function AuthNote({ id }: { id: string }) {
  const own = useDoc<'grpc'>(id)?.auth;
  const parent = useParent(id);
  const levels = useLevels(id);
  const auth = own ?? (parent ? inheritedAuth(levels)?.value : null);
  if (!auth || CARRIED.includes(auth.type)) return null;
  return (
    <Banner kind="warn">
      {t('{type} auth does not work with gRPC, choose another type in the Authorization section.', {
        type: authName(auth),
      })}
    </Banner>
  );
}
