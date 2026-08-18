import { WarningIcon } from "./icons";
import "./ErrorBanner.css";

interface ErrorBannerProps {
  message: string;
}

export function ErrorBanner({ message }: ErrorBannerProps) {
  return (
    <div className="error-banner" role="alert">
      <WarningIcon className="error-banner__icon" aria-hidden="true" />
      <span>{message}</span>
    </div>
  );
}
