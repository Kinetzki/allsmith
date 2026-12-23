import { Component, type ErrorInfo, type ReactNode } from "react";

import { Button } from "../shared/ui";

interface ErrorBoundaryProps {
  /** What stopped working, as the user knows it. */
  area: string;
  children: ReactNode;
}

/** Keeps a defect in one area from taking the whole window down. */
export class ErrorBoundary extends Component<ErrorBoundaryProps, { error: Error | null }> {
  override state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  override componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(`${this.props.area} failed`, error, info.componentStack);
  }

  override render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="ap-broken" role="alert">
        <h2>{this.props.area} stopped working</h2>
        <p>{error.message}</p>
        <Button onClick={() => this.setState({ error: null })}>Try again</Button>
      </div>
    );
  }
}
