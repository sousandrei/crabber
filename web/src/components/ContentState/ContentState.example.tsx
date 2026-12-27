import { Download, RotateCw, Unplug } from "lucide-react";
import { useState, useTransition } from "react";
import { Button } from "../Button/Button";
import { ContentState } from "./ContentState";

export function RetryExample() {
  const [connected, setConnected] = useState(false);
  const [pending, startTransition] = useTransition();

  function retry() {
    startTransition(async () => {
      await new Promise((resolve) => setTimeout(resolve, 750));
      startTransition(() => setConnected(true));
    });
  }

  return connected ? (
    <ContentState
      icon={Download}
      title="No active downloads"
      description="New downloads will appear here as soon as they start."
    />
  ) : (
    <ContentState
      icon={Unplug}
      tone="error"
      title="Can’t load downloads"
      description="Crabber isn’t responding. Check your connection and try again."
      action={
        <Button variant="secondary" pending={pending} onClick={retry}>
          {!pending && <RotateCw size={17} aria-hidden />}
          {pending ? "Retrying…" : "Try again"}
        </Button>
      }
    />
  );
}
