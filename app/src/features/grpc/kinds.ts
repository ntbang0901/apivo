import type { GrpcMethodKind } from '@/engine/api';
import { t } from '@/i18n';

export const kindName = (kind: GrpcMethodKind): string =>
  ({
    unary: t('unary'),
    serverStream: t('server streaming'),
    clientStream: t('client streaming'),
    bidi: t('bidirectional'),
  })[kind];

/** `shop.v1.Orders/Create` becomes `Orders/Create`. */
export const shortMethod = (path: string): string => path.replace(/^(?:[\w]+\.)+(?=[^.]*\/)/, '');
