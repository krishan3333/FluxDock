import { Component, type ErrorInfo, type ReactNode } from "react";

interface GuardProps {
  children: ReactNode;
  /** Takes the place of what could not be drawn. */
  fallback: (retry: () => void) => ReactNode;
  onError?: () => void;
}

/** Without one, a mistake in any part takes everything off the screen. */
export class Guard extends Component<GuardProps, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override componentDidCatch(error: unknown, { componentStack }: ErrorInfo) {
    console.error("Could not be drawn", error, componentStack);
    this.props.onError?.();
  }

  override render() {
    return this.state.failed ? this.props.fallback(() => this.setState({ failed: false })) : this.props.children;
  }
}
