import type { MessageInitShape } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { useEffect, useState } from "react";
import { useSession } from "../../api/context";
import type { SetupSettingsSchema } from "../../api/generated/crabber/v1/setup_pb";
import { Button } from "../../components/Button/Button";
import styles from "./Administration.module.css";

export type Draft = Extract<
  MessageInitShape<typeof SetupSettingsSchema>,
  { $typeName?: undefined }
>;
type Props = {
  draft: Draft;
  saving: boolean;
  setSaving: (value: boolean) => void;
  discard: () => void;
};

export function settingsError(error: unknown) {
  const { code, rawMessage } = ConnectError.from(error);
  if (code === Code.FailedPrecondition || code === Code.InvalidArgument) return rawMessage;
  if (code === Code.DeadlineExceeded)
    return "The settings check timed out. Try again or remove the pending connection.";
  if (code === Code.Unauthenticated) return "Sign in again to check your settings.";
  if (code === Code.Unavailable)
    return "Couldn’t reach Crabber. Check your connection and try again.";
  return "Crabber couldn’t check these settings. Try again.";
}

export function useValidation(draft: Draft) {
  const { api } = useSession();
  const [checked, setChecked] = useState<{ draft: Draft; completed?: string; error?: string }>();
  const [retry, setRetry] = useState<{ draft: Draft }>();

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    async function check() {
      try {
        const result = await api.setup.validateSetup(
          { settings: draft },
          { signal, timeoutMs: 120_000 },
        );
        if (!signal.aborted) setChecked({ draft, completed: result.usenetComplete });
      } catch (error) {
        if (!signal.aborted) setChecked({ draft, error: settingsError(error) });
      }
    }
    const timer = setTimeout(check, retry?.draft === draft ? 0 : 450);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [api, draft, retry]);

  const valid = checked?.draft === draft && !checked.error;
  const error = checked?.draft === draft ? checked.error : undefined;
  return {
    valid,
    completed: valid ? checked.completed : undefined,
    error,
    failed: (cause: unknown) => setChecked({ draft, error: settingsError(cause) }),
    retry: () => {
      setChecked(undefined);
      setRetry({ draft });
    },
  };
}
export function SaveSettings({ draft, saving, setSaving, discard }: Props) {
  const { api, signOut } = useSession();
  const { valid, error, failed, retry } = useValidation(draft);
  async function save() {
    if (!valid || saving) return;
    setSaving(true);
    try {
      await api.setup.completeSetup({ settings: draft }, { timeoutMs: 120_000 });
      await signOut();
    } catch (error) {
      failed(error);
      setSaving(false);
    }
  }
  return (
    <div className={styles.footer}>
      <span role="status">
        {error ??
          (saving
            ? "Applying changes…"
            : valid
              ? "Saving reloads Crabber. You’ll need to sign in again."
              : "Checking settings…")}
      </span>
      <Button variant="ghost" disabled={saving} onClick={discard}>
        Discard
      </Button>
      {error ? (
        <Button variant="secondary" onClick={retry}>
          Check again
        </Button>
      ) : (
        <Button disabled={!valid} pending={saving} onClick={save}>
          Save changes
        </Button>
      )}
    </div>
  );
}
