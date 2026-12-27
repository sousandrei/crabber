import { createContext, useEffect, useState } from "react";
import { useSession } from "../../api/context";
import type { WatchDownloadsResponse } from "../../api/generated/crabber/v1/download_pb";

type Downloads = { snapshot?: WatchDownloadsResponse; failed: boolean; retry: () => void };
export const DownloadContext = createContext<Downloads>({ failed: false, retry: () => {} });

export function useDownloads(): Downloads {
  const { api, downloadsConfigured } = useSession();
  const [snapshot, setSnapshot] = useState<WatchDownloadsResponse>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!downloadsConfigured || failed) return;
    let controller: AbortController | undefined;
    async function watch(signal: AbortSignal) {
      try {
        for await (const value of api.downloads.watchDownloads({}, { signal })) {
          if (!signal.aborted) setSnapshot(value);
        }
      } catch {
        /* A stopped stream needs a fresh snapshot. */
      }
      if (!signal.aborted) {
        setFailed(true);
        setSnapshot(undefined);
      }
    }
    function refresh() {
      controller?.abort();
      if (document.hidden) return;
      controller = new AbortController();
      void watch(controller.signal);
    }
    refresh();
    document.addEventListener("visibilitychange", refresh);
    return () => {
      controller?.abort();
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [api, downloadsConfigured, failed]);
  return { snapshot, failed, retry: () => setFailed(false) };
}
