import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useState } from "react";
import { useSession } from "../../../api/context";
import type { RemovalJob } from "../seasons/selection";
import type { DownloadPreferences } from "./DownloadFields";
import { policies, preferences, request } from "./preferences";

type Change =
  | { kind: "download" | "stop" | "cancel" | "retention"; id: string }
  | {
      kind: "batch";
      ids: string[];
      items: RemovalJob[];
      onAccepted?: (id: string) => void;
      onRemoved?: (item: RemovalJob) => void;
    };

function useRequests(id: string) {
  const { api, adult, downloadsConfigured, administrator } = useSession();
  const [choosing, setChoosing] = useState(false);
  const [removal, review] = useState<{ items: RemovalJob[] }>();
  const cache = useQueryClient();
  const saved = useQuery({
    queryKey: ["request-defaults"],
    enabled: downloadsConfigured,
    queryFn: ({ signal }) => api.selections.getRequestDefaults({}, { signal }),
  });
  const selection = useQuery({
    queryKey: ["selection", id, adult],
    enabled: downloadsConfigured,
    queryFn: ({ signal }) => api.selections.getSelection({ id, adult }, { signal }),
  });
  const [draft, setDraft] = useState<DownloadPreferences>();
  const initial = preferences(saved.data, selection.data?.retentionOverride);
  const value = draft ?? initial;
  const mutation = useMutation({
    mutationFn: async (change: Change) => {
      switch (change.kind) {
        case "batch":
          // Submit additions first so a rejected request never triggers deletion.
          for (const target of change.ids) {
            await api.selections.download({ ...request(target, value), adult });
            change.onAccepted?.(target);
          }

          for (const item of change.items) {
            if (item.retained?.length)
              await api.selections.narrowSelection({
                acquisitionId: item.acquisitionId,
                downloadId: item.downloadId,
                confirmedMediaIds: item.affectedMediaIds,
                retainedMediaIds: item.retained,
              });
            else if (item.downloadId)
              await api.selections.delete({
                downloadId: item.downloadId,
                confirmedMediaIds: item.affectedMediaIds,
              });
            else await api.selections.cancel({ acquisitionId: item.acquisitionId });
            change.onRemoved?.(item);
          }
          if (change.items.length)
            await cache.invalidateQueries({ queryKey: ["title", id, adult] });
          break;
        case "download":
          await api.selections.download({ ...request(change.id, value), adult });
          break;
        case "stop":
          await api.selections.cancel({ collectionId: change.id });
          break;
        case "cancel":
          await api.selections.cancel({ acquisitionId: change.id });
          break;
        case "retention":
          await api.selections.setRetention({ id, adult, policy: policies[value.retention] });
          break;
      }
    },
    onSettled: async () => {
      await Promise.all(
        ["selection", "selections", "request-defaults", "resources"].map((key) =>
          cache.invalidateQueries({ queryKey: [key] }),
        ),
      );
    },
  });
  const loading = downloadsConfigured && (saved.isPending || selection.isPending);
  const busy = mutation.isPending || loading;
  const failed = saved.isError || selection.isError;
  const ready = !!selection.data && !!saved.data && !busy && !failed;
  return {
    removal,
    review,
    choosing,
    setChoosing: (open: boolean) => {
      mutation.reset();
      setChoosing(open);
    },
    value,
    setDraft,
    selection: selection.data,
    busy,
    loading,
    ready,
    administrator,
    downloadsConfigured,
    retentionChanged: value.retention !== initial.retention,
    change: mutation.mutate,
    error: mutation.isError,
    failed,
    retry: () => {
      if (saved.isError) void saved.refetch();
      if (selection.isError) void selection.refetch();
    },
  };
}

const Context = createContext<ReturnType<typeof useRequests> | null>(null);
export function Requests({ id, children }: { id: string; children: ReactNode }) {
  const requests = useRequests(id);
  return <Context.Provider value={requests}>{children}</Context.Provider>;
}
export function useTitleRequests() {
  const context = useContext(Context);
  if (!context) throw new Error("Missing title requests");
  return context;
}
