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
  preview: boolean;
  saving: boolean;
  setSaving: (value: boolean) => void;
  discard: () => void;
};

function reason(error: unknown) {
  const { code, rawMessage } = ConnectError.from(error);
  if (code === Code.FailedPrecondition || code === Code.InvalidArgument) return rawMessage;
  return "Couldn’t reach Crabber. Check your connection and try again.";
}

export function useValidation(draft: Draft, preview = false) {
  const { api } = useSession();
  const [checked, setChecked] = useState<{ draft: Draft; error?: string }>();
  const [retry, setRetry] = useState<{ draft: Draft }>();

  useEffect(() => {
    if (preview) return;
    const controller = new AbortController();
    const { signal } = controller;
    async function check() {
      try {
        await api.setup.validateSetup({ settings: draft }, { signal, timeoutMs: 60000 });
        if (!signal.aborted) setChecked({ draft });
      } catch (error) {
        if (!signal.aborted) setChecked({ draft, error: reason(error) });
      }
    }
    const timer = setTimeout(check, retry?.draft === draft ? 0 : 450);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [api, draft, preview, retry]);

  const valid = checked?.draft === draft && !checked.error;
  const error = checked?.draft === draft ? checked.error : undefined;
  return {
    valid,
    error,
    failed: (cause: unknown) => setChecked({ draft, error: reason(cause) }),
    retry: () => {
      setChecked(undefined);
      setRetry({ draft });
    },
  };
}
export function SaveSettings({ draft, preview, saving, setSaving, discard }: Props) {
  const { api, signOut } = useSession();
  const { valid, error, failed, retry } = useValidation(draft, preview);
  async function save() {
    if (preview || !valid || saving) return;
    setSaving(true);
    try {
      await api.setup.completeSetup({ settings: draft }, { timeoutMs: 60000 });
      await signOut();
    } catch (error) {
      failed(error);
      setSaving(false);
    }
  }
  return (
    <div className={styles.footer}>
      {!preview && (
        <span role="status">
          {error ??
            (saving
              ? "Applying changes…"
              : valid
                ? "Saving reloads Crabber. You’ll need to sign in again."
                : "Checking settings…")}
        </span>
      )}
      <Button variant="ghost" disabled={saving} onClick={discard}>
        Discard
      </Button>
      {!preview &&
        (error ? (
          <Button variant="secondary" onClick={retry}>
            Check again
          </Button>
        ) : (
          <Button disabled={!valid} pending={saving} onClick={save}>
            Save changes
          </Button>
        ))}
    </div>
  );
}
