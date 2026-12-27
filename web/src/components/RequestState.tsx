import { Unplug } from "lucide-react";
import { Button } from "./Button/Button";
import { ContentState } from "./ContentState/ContentState";
import { Skeleton } from "./Skeleton/Skeleton";

export function Loading() {
  return (
    <div role="status" aria-label="Loading">
      <Skeleton height="12rem" borderRadius={20} />
    </div>
  );
}

export function RequestError({
  retry,
  pending,
  title,
}: {
  retry: () => void;
  pending: boolean;
  title: string;
}) {
  return (
    <ContentState
      icon={Unplug}
      tone="error"
      title={title}
      description="Check your connection and try again."
      action={
        <Button pending={pending} variant="secondary" onClick={() => retry()}>
          Try again
        </Button>
      }
    />
  );
}
