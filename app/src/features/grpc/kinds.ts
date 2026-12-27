import type { GrpcMethodKind } from '@/engine/api';
import { t } from '@/i18n';

export const kindName = (kind: GrpcMethodKind): string =>
  ({
    unary: t('một-một'),
    serverStream: t('server gửi nhiều'),
    clientStream: t('client gửi nhiều'),
    bidi: t('hai chiều'),
  })[kind];

/** `shop.v1.Orders/Create` thành `Orders/Create`. */
export const shortMethod = (path: string): string => path.replace(/^(?:[\w]+\.)+(?=[^.]*\/)/, '');
