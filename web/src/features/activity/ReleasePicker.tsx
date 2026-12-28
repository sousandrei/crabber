import { Button as Option } from "@base-ui/react/button";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, ListFilter } from "lucide-react";
import { useEffect, useState } from "react";
import { useSession } from "../../api/context";
import type { ReleaseOption } from "../../api/generated/crabber/v1/selection_pb";
import { Button } from "../../components/Button/Button";
import { IconButton } from "../../components/IconButton/IconButton";
import { Dialog } from "../../components/Overlay/Dialog";
import { bytes } from "../capacity/sizes";
import styles from "./ReleasePicker.module.css";

type Target = {
  acquisitionId: string;
  downloadId: string;
  title: string;
  percent?: number;
};

function Details({ release }: { release: ReleaseOption }) {
  const { title, quality, protocol, sizeBytes, seeders, indexer, current } = release;
  const warnings = [
    release.outsidePreset && "Outside your quality settings",
    protocol === "Torrent" && seeders === 0 && "No seeders reported. This download may stall.",
    protocol === "Torrent" && seeders === 1 && "Only one seeder reported.",
  ].filter(Boolean);

  return (
    <>
      <strong>{title}</strong>
      <span>
        {[
          current && "Current",
          quality,
          sizeBytes ? bytes(sizeBytes) : "Size unknown",
          protocol,
          seeders !== undefined && seeders > 1 && `${seeders} seeders`,
          indexer,
        ]
          .filter(Boolean)
          .join(" · ")}
      </span>
      {warnings.length > 0 && <span className={styles.warning}>{warnings.join(" · ")}</span>}
    </>
  );
}

export function ReleasePicker({ acquisitionId, downloadId, title, percent }: Target) {
  const { api } = useSession();
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState<ReleaseOption>();
  const target = { acquisitionId, downloadId };
  const options = useQuery({
    queryKey: ["releases", target],
    enabled: open,
    queryFn: ({ signal }) => api.selections.listReleases(target, { signal, timeoutMs: 160000 }),
    retry: false,
    refetchOnWindowFocus: false,
    gcTime: 0,
  });
  const choose = useMutation({
    mutationFn: (releaseId: string) =>
      api.selections.chooseRelease({ ...target, releaseId }, { timeoutMs: 160000 }),
    onSuccess: () => {
      setOpen(false);
      setSelected(undefined);
      void client.invalidateQueries({ queryKey: ["selections", "activity"] });
    },
  });

  const { isSuccess, reset } = choose;
  useEffect(() => {
    if (!isSuccess) return;
    const timer = setTimeout(reset, 5000);
    return () => clearTimeout(timer);
  }, [isSuccess, reset]);

  const releases = options.data?.releases ?? [];
  return (
    <Dialog
      trigger={
        <IconButton
          icon={choose.isSuccess ? Check : ListFilter}
          variant="ghost"
          label={`${isSuccess ? "Download queued" : "Find alternatives"} · ${title}`}
        />
      }
      title={
        selected
          ? downloadId
            ? "Replace download?"
            : "Download this version?"
          : "Find alternatives"
      }
      description={title}
      open={open}
      onOpenChange={(next) => {
        if (choose.isPending) return;
        setOpen(next);
        setSelected(undefined);
        choose.reset();
      }}
      actions={
        selected && (
          <>
            <Button
              variant="ghost"
              disabled={choose.isPending}
              onClick={() => {
                setSelected(undefined);
                choose.reset();
                void options.refetch();
              }}
            >
              Back
            </Button>
            <Button pending={choose.isPending} onClick={() => choose.mutate(selected.id)}>
              {downloadId ? "Replace download" : "Download"}
            </Button>
          </>
        )
      }
    >
      {selected ? (
        <div className={styles.summary}>
          <Details release={selected} />
          {downloadId && (
            <p>
              Once the new release passes checks, Crabber will remove the current download
              {percent ? ` (${percent}% complete)` : ""} and start over.
            </p>
          )}
          {choose.isError && (
            <p role="alert">Couldn’t queue this download. Go back to refresh the list.</p>
          )}
        </div>
      ) : options.isFetching ? (
        <p role="status">Checking indexers…</p>
      ) : options.isError ? (
        <p role="alert">Couldn’t load alternatives. Check the download status and try again.</p>
      ) : (
        <>
          {options.data?.incomplete && <p role="status">Some indexers didn’t respond.</p>}
          {!releases.some((item) => !item.current) && <p>No alternatives found yet.</p>}
          {releases.map((item) => (
            <Option
              key={item.id}
              className={styles.option}
              disabled={item.current}
              onClick={() => setSelected(item)}
            >
              <Details release={item} />
            </Option>
          ))}
        </>
      )}
    </Dialog>
  );
}
