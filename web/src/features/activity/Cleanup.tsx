import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useSession } from "../../api/context";
import type { ActivityUnit, CleanupDownload } from "../../api/generated/crabber/v1/selection_pb";
import { Button } from "../../components/Button/Button";
import { Checkbox } from "../../components/Choice/Checkbox";
import { Dialog, DialogClose } from "../../components/Overlay/Dialog";
import { RequestError } from "../../components/RequestState";
import { bytes } from "../capacity/sizes";
import styles from "./Cleanup.module.css";
import { cleanupChoices } from "./cleanupChoices";

export function Cleanup({ units, full }: { units: ActivityUnit[]; full: boolean }) {
  const { api, adult } = useSession();
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);

  const review = useQuery({
    queryKey: ["cleanup", adult],
    queryFn: ({ signal }) => api.selections.reviewCleanup({ adult }, { signal }),
    enabled: open,
    retry: false,
    refetchOnWindowFocus: false,
  });
  const choices = open ? cleanupChoices(review.data?.downloads ?? [], units) : [];
  const selected = choices.filter((choice) => picked.includes(choice.key));
  const total = selected.reduce((sum, choice) => sum + choice.download.estimatedBytes, 0n);

  const remove = useMutation({
    mutationFn: async (downloads: CleanupDownload[]) => {
      for (const { downloadId, mediaIds } of downloads) {
        await api.selections.delete({
          downloadId,
          confirmedMediaIds: mediaIds,
          earlyCleanup: true,
        });
      }
    },
    onSuccess: () => setOpen(false),
    onError: () => {
      setPicked([]);
      void review.refetch();
    },
    onSettled: () => {
      for (const key of ["selection", "selections", "resources"]) {
        void client.invalidateQueries({ queryKey: [key] });
      }
    },
  });
  const blocked = review.isFetching || review.isError || remove.isPending;

  return (
    <div className={styles.prompt}>
      <span>{full ? "The download folder is full." : "A download is waiting for space."}</span>
      <Dialog
        open={open}
        onOpenChange={(next) => {
          if (remove.isPending) return;
          setPicked([]);
          remove.reset();
          setOpen(next);
        }}
        trigger={<Button variant="secondary">Review cleanup</Button>}
        title="Free up space"
        description="Remove watched downloads from the shared library. Crabber checks free space before retrying."
        actions={
          <>
            <DialogClose
              render={
                <Button disabled={remove.isPending} variant="ghost">
                  Cancel
                </Button>
              }
            />
            <Button
              variant="danger"
              pending={remove.isPending}
              disabled={blocked || !selected.length}
              onClick={() => remove.mutate(selected.map((choice) => choice.download))}
            >
              {selected.length ? `Remove about ${bytes(total)}` : "Remove selected"}
            </Button>
          </>
        }
      >
        {remove.isError && (
          <p role="alert">
            Couldn’t remove everything. Check the remaining downloads before trying again.
          </p>
        )}
        {review.isError ? (
          <RequestError
            title="Couldn’t check watch history"
            pending={review.isFetching}
            retry={review.refetch}
          />
        ) : review.isFetching ? (
          <p role="status">Checking watch history…</p>
        ) : choices.length ? (
          <div className={styles.list}>
            {choices.map(({ key, label }) => (
              <Checkbox
                key={key}
                label={label}
                disabled={blocked}
                checked={picked.includes(key)}
                onCheckedChange={(checked) =>
                  setPicked((current) =>
                    checked ? [...current, key] : current.filter((k) => k !== key),
                  )
                }
              />
            ))}
          </div>
        ) : (
          <p>No watched downloads are available for early removal.</p>
        )}
      </Dialog>
    </div>
  );
}
