import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useSession } from "../../../api/context";
import { TitleKind, type TitleMember } from "../../../api/generated/crabber/v1/discovery_pb";
import { Button } from "../../../components/Button/Button";
import { Checkbox } from "../../../components/Choice/Checkbox";
import { Accordion } from "../../../components/Expansion/Accordion";
import { RequestError } from "../../../components/RequestState";
import { Skeleton } from "../../../components/Skeleton/Skeleton";
import { useTitleRequests } from "../options/Requests";
import { EpisodeChoices } from "./EpisodeChoices";
import {
  expandSeries,
  type Picks,
  remaining,
  summary,
  targets,
  toggleEpisode,
  toggleGroup,
} from "./picks";
import styles from "./SeasonList.module.css";

function ordered(members: TitleMember[]) {
  return members
    .flatMap(({ title, position }) => (title?.id ? [{ title, position, id: title.id }] : []))
    .sort((a, b) => (a.position ?? Infinity) - (b.position ?? Infinity));
}

export function Series({ id }: { id: string }) {
  const { api } = useSession();
  const { choosing, setChoosing, change, busy, ready, error, removalFailed, selection } =
    useTitleRequests();
  const [picks, setPicks] = useState<Picks>(new Map());
  const section = useRef<HTMLElement>(null);
  useEffect(() => {
    if (choosing) {
      section.current?.focus({ preventScroll: true });
      section.current?.scrollIntoView({ block: "start" });
    } else setPicks(new Map());
  }, [choosing]);
  const result = useQuery({
    queryKey: ["seasons", id],
    queryFn: ({ signal }) => api.discovery.listSeasons({ seriesId: id }, { signal }),
  });
  if (result.isPending) return <Skeleton height="4rem" />;
  if (!result.data)
    return (
      <RequestError title="Can’t load seasons" pending={result.isFetching} retry={result.refetch} />
    );

  const seasons = ordered(result.data.seasons);
  const special = ({ title, position }: (typeof seasons)[number]) =>
    title.kind === TitleKind.SPECIALS || position === 0;
  seasons.sort((a, b) => Number(special(a)) - Number(special(b)));
  const first = seasons[0];
  const managing = !!selection?.selected.length;
  const heading = managing ? "Manage downloads" : "Choose what to download";
  const whole = picks.get(id) === "all";
  const ids = targets(picks);
  const seasonIds = seasons.map((season) => season.id);
  const expanded = expandSeries(picks, id, seasonIds);
  function accepted(target: string) {
    setPicks((current) => remaining(current, target));
  }

  function episodes(parent: string) {
    return (
      <EpisodeChoices
        id={parent}
        canRemove={ready && !ids.length}
        picked={whole ? "all" : picks.get(parent)}
        disabled={busy}
        onPick={(available, episode, checked) =>
          setPicks((current) =>
            toggleEpisode(
              expandSeries(current, id, seasonIds),
              parent,
              available,
              episode,
              checked,
            ),
          )
        }
      />
    );
  }
  return (
    <section ref={section} tabIndex={-1} aria-label="Series episodes" className={styles.seasons}>
      <h2>{choosing ? heading : first ? "Seasons" : "Episodes"}</h2>
      {choosing && (
        <div className={styles.picker}>
          <div>
            <Checkbox
              label={managing ? "Add whole series" : "Whole series"}
              checked={whole}
              disabled={busy}
              onCheckedChange={(checked) => setPicks(toggleGroup(new Map(), id, checked))}
            />
          </div>
          <span className={styles.detail}>Whole seasons and series include future episodes.</span>
        </div>
      )}
      {first ? (
        <Accordion
          defaultValue={[first.id]}
          items={seasons.map(({ title, id }) => {
            const picked = picks.get(id);
            return {
              value: id,
              before: choosing && (
                <div className={styles.check}>
                  <Checkbox
                    hideLabel
                    label={`${managing ? "Add" : "Select"} ${title.displayTitle}`}
                    checked={whole || picked === "all"}
                    indeterminate={!whole && picked instanceof Set}
                    disabled={busy}
                    onCheckedChange={(checked) => setPicks(toggleGroup(expanded, id, checked))}
                  />
                </div>
              ),
              label: (
                <span className={styles.summary}>
                  {title.displayTitle}
                  {picked instanceof Set && !whole && <small>{picked.size} selected</small>}
                </span>
              ),
              content: episodes(id),
            };
          })}
        />
      ) : (
        episodes(id)
      )}
      {choosing && (
        <div className={styles.confirm}>
          <span role="status">
            {managing && !ids.length ? "Uncheck an episode to review removal." : summary(picks, id)}
          </span>
          <Button
            disabled={!ready || !ids.length}
            pending={busy}
            onClick={() =>
              change(
                { kind: "batch", ids, onAccepted: accepted },
                { onSuccess: () => setChoosing(false) },
              )
            }
          >
            Download selected
          </Button>
          {error && (
            <span role="alert">
              {removalFailed
                ? "Couldn’t remove this selection. Review it and try again."
                : "Couldn’t finish. The remaining items are still selected."}
            </span>
          )}
        </div>
      )}
    </section>
  );
}
