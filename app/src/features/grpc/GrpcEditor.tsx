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

/** Kiểu xác thực đi được trong metadata của gRPC. */
const CARRIED = [NO_AUTH, 'apikey', 'basic', 'bearer', 'oauth2', 'jwt', 'asap'];

/** Khung soạn một lời gọi gRPC, kèm kết quả của nó. */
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

/** Kiểu xác thực không đi được với gRPC thì nói ngay lúc chọn, không đợi tới lúc gọi. */
function AuthNote({ id }: { id: string }) {
  const own = useDoc<'grpc'>(id)?.auth;
  const parent = useParent(id);
  const levels = useLevels(id);
  const auth = own ?? (parent ? inheritedAuth(levels)?.value : null);
  if (!auth || CARRIED.includes(auth.type)) return null;
  return (
    <Banner kind="warn">
      {t('{type} auth does not work with gRPC, choose another type in the Auth section.', {
        type: authName(auth),
      })}
    </Banner>
  );
}
