import { useQueries, useQuery } from "@tanstack/react-query";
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
import { coverage, preserveAdditions, removalJobs } from "./selection";

function ordered(members: TitleMember[]) {
  return members
    .flatMap(({ title, position }) => (title?.id ? [{ title, position, id: title.id }] : []))
    .sort((a, b) => (a.position ?? Infinity) - (b.position ?? Infinity));
}

export function Series({ id }: { id: string }) {
  const { api } = useSession();
  const { choosing, setChoosing, change, busy, ready, error, removalFailed, selection, review } =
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
  const seasons = ordered(result.data?.seasons ?? []);
  const managing = !!selection?.selected.length;
  const parents = seasons.length ? seasons.map((s) => s.id) : [id];
  const members = useQueries({
    queries: parents.map((parentId) => ({
      queryKey: ["episodes", parentId],
      enabled: result.isSuccess && choosing && (managing || picks.get(parentId) instanceof Set),
      queryFn: ({ signal }) => api.discovery.listEpisodes({ parentId }, { signal }),
    })),
  });
  const groups = new Map(
    parents.map((key, i) => [
      key,
      members[i]?.data?.episodes.flatMap(({ title }) => (title?.id ? [title.id] : [])) ?? [],
    ]),
  );
  const saved = new Set(selection?.selected.map((row) => row.mediaId));

  if (result.isPending) return <Skeleton height="4rem" />;
  if (!result.data)
    return (
      <RequestError title="Can’t load seasons" pending={result.isFetching} retry={result.refetch} />
    );

  const special = ({ title, position }: (typeof seasons)[number]) =>
    title.kind === TitleKind.SPECIALS || position === 0;
  seasons.sort((a, b) => Number(special(a)) - Number(special(b)));
  const first = seasons[0];

  const heading = managing ? "Manage downloads" : "Choose what to download";
  const whole = picks.get(id) === "all";
  const ids = targets(picks);
  const seasonIds = seasons.map((season) => season.id);
  const expanded = expandSeries(picks, id, seasonIds);
  const allIds = [...groups.values()].flat();
  const complete = members.every((result) => result.isSuccess);
  const everySeason = parents.every(
    (key) => coverage(groups.get(key) ?? [], saved, expanded.get(key)).checked,
  );
  const allChecked = whole || everySeason;
  const groupDraft = [...expanded.values()].includes("all");
  const partial = !allChecked && (managing || ids.length > 0);

  function remove(episodeIds: string[]) {
    const items = removalJobs(selection?.selected ?? [], episodeIds);
    if (!items.length) return;
    const removed = new Set(items.flatMap((item) => item.affectedMediaIds));
    review({
      items,
      onConfirm: () => {
        if (groupDraft) setPicks(preserveAdditions(expanded, groups, saved, removed));
      },
    });
  }

  function accepted(target: string) {
    setPicks((current) => remaining(current, target));
  }

  function episodes(parent: string) {
    return (
      <EpisodeChoices
        id={parent}
        onRemove={(episode) => remove([episode])}
        picked={expanded.get(parent)}
        disabled={!ready || (managing && !complete && groupDraft)}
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
              label="Whole series"
              checked={allChecked}
              indeterminate={partial}
              disabled={!ready || (managing && !complete)}
              onCheckedChange={(checked) => {
                if (!checked && !ids.length) remove(allIds);
                else setPicks(toggleGroup(new Map(), id, checked));
              }}
            />
          </div>
          <span className={styles.detail}>Whole seasons and series include future episodes.</span>
        </div>
      )}
      {first ? (
        <Accordion
          items={seasons.map(({ title, id }) => {
            const picked = expanded.get(id);
            const episodeIds = groups.get(id) ?? [];
            const state = coverage(episodeIds, saved, picked);
            return {
              value: id,
              before: choosing && (
                <div className={styles.check}>
                  <Checkbox
                    hideLabel
                    label={`Select ${title.displayTitle}`}
                    checked={state.checked}
                    indeterminate={state.indeterminate}
                    disabled={!ready || (managing && !episodeIds.length && !complete)}
                    onCheckedChange={(checked) => {
                      if (!checked && !picked) remove(episodeIds);
                      else setPicks(toggleGroup(expanded, id, checked));
                    }}
                  />
                </div>
              ),
              label: (
                <span className={styles.summary}>
                  {title.displayTitle}
                  {choosing && state.count > 0 && (
                    <small>
                      {state.count} of {episodeIds.length} selected
                    </small>
                  )}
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
            {managing && !ids.length
              ? "Uncheck an episode or season to review removal."
              : summary(picks, id)}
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
