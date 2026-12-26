import { Component, type ReactNode } from 'react';

interface Props {
  children: ReactNode;
  /** Vẽ thay cho phần hỏng. */
  fallback: (retry: () => void) => ReactNode;
  onError: (error: unknown) => void;
  /** Đổi giá trị này là vẽ lại từ đầu, vì bên trong đã là thứ khác. */
  resetKey?: string;
}

/** Chặn lỗi lúc vẽ lại ở đây. Không có nó thì React gỡ cả app khỏi trang. Chỉ class làm được việc này. */
export class Guard extends Component<Props, { isBroken: boolean }> {
  override state = { isBroken: false };

  static getDerivedStateFromError() {
    return { isBroken: true };
  }

  override componentDidCatch(error: unknown) {
    this.props.onError(error);
  }

  override componentDidUpdate({ resetKey }: Props) {
    if (this.state.isBroken && resetKey !== this.props.resetKey) this.retry();
  }

  retry = () => this.setState({ isBroken: false });

  override render() {
    const { children, fallback } = this.props;
    return this.state.isBroken ? fallback(this.retry) : children;
  }
}
