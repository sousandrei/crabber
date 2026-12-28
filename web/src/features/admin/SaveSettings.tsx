import type { MessageInitShape } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useSession } from "../../api/context";
import type { SetupSettingsSchema } from "../../api/generated/crabber/v1/setup_pb";

export type Draft = Extract<
  MessageInitShape<typeof SetupSettingsSchema>,
  { $typeName?: undefined }
>;

export function settingsError(error: unknown) {
  const { code, rawMessage } = ConnectError.from(error);
  if (code === Code.FailedPrecondition || code === Code.InvalidArgument) return rawMessage;
  if (code === Code.DeadlineExceeded) return "The settings check timed out. Try again.";
  if (code === Code.Unauthenticated) return "Sign in again to check your settings.";
  if (code === Code.Unavailable)
    return "Couldn’t reach Crabber. Check your connection and try again.";
  return "Crabber couldn’t verify these settings. Try again.";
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

export function useSaveSettings() {
  const { api } = useSession();
  const cache = useQueryClient();
  const [saving, setSaving] = useState(false);
  const [disconnected, setDisconnected] = useState(false);

  async function save(settings: Draft) {
    if (!Object.keys(settings).length) return;
    setSaving(true);
    try {
      // CompleteSetup validates the patch before writing it.
      const { reloading } = await api.setup.completeSetup({ settings }, { timeoutMs: 120_000 });
      await cache.cancelQueries({ queryKey: ["settings"] });

      // Retry reads only. A successful write must never be resubmitted.
      for (let attempt = 0; attempt < 20; attempt++) {
        if (reloading || attempt) await new Promise((resolve) => setTimeout(resolve, 750));
        try {
          const fresh = await api.setup.getSettings({}, { timeoutMs: 2000 });
          cache.setQueryData(["settings"], fresh);
          if (fresh.setup) cache.setQueryData(["setup"], fresh.setup);
          void cache.invalidateQueries({
            predicate: (query) =>
              !["identity", "settings", "setup"].includes(String(query.queryKey[0])),
          });
          return;
        } catch (error) {
          if (ConnectError.from(error).code === Code.Unauthenticated) break;
        }
      }
      setDisconnected(true);
    } finally {
      setSaving(false);
    }
  }
  return { save, saving, disconnected };
}
