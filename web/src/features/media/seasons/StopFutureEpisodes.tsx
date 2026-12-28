import { Button } from "../../../components/Button/Button";
import { AlertDialog } from "../../../components/Overlay/AlertDialog";
import { useTitleRequests } from "../options/Requests";

type Props = { id: string; name: string; scope: "series" | "season" };

export function StopFutureEpisodes({ id, name, scope }: Props) {
  const { ready, change, selection } = useTitleRequests();
  const season = scope === "season";
  const separateSeasons = !season && selection?.futureSeasonIds.length;
  const label = season ? "Stop this season" : "Stop future episodes";
  let description = "Existing requests and downloads will stay in the shared library.";
  if (season && selection?.futureRequestedBy) {
    description += " The series is still selected, so new episodes will continue to download.";
  }
  if (separateSeasons) {
    description += " Seasons you selected separately will still download new episodes.";
  }

  return (
    <AlertDialog
      title={season ? "Stop requesting this season?" : "Stop future episodes?"}
      description={description}
      trigger={
        <Button variant={season ? "ghost" : "secondary"} disabled={!ready}>
          {label}
        </Button>
      }
      confirmLabel={label}
      onConfirm={() => change({ kind: "stop", id })}
    >
      {name}
    </AlertDialog>
  );
}
