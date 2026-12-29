import { Component, type ReactNode } from 'react';

interface Props {
  children: ReactNode;
  /** Drawn instead of the broken part. */
  fallback: (retry: () => void) => ReactNode;
  onError: (error: unknown) => void;
  /** Changing this value draws from scratch, because the content inside is now something else. */
  resetKey?: string;
}

/**
 * Catches render errors here. Without it React removes the whole app from the page. Only a class can do this.
 */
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
