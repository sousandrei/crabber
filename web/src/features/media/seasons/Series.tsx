import { useQueries, useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useSession } from "../../../api/context";
import { TitleKind, type TitleMember } from "../../../api/generated/crabber/v1/discovery_pb";
import { Checkbox } from "../../../components/Choice/Checkbox";
import { Accordion } from "../../../components/Expansion/Accordion";
import { RequestError } from "../../../components/RequestState";
import { Skeleton } from "../../../components/Skeleton/Skeleton";
import { useTitleRequests } from "../options/Requests";
import { DraftBar } from "./DraftBar";
import { EpisodeChoices } from "./EpisodeChoices";
import { expandSeries, type Picks, targets, toggleEpisode, toggleGroup } from "./picks";
import styles from "./SeasonList.module.css";
import { StopFutureEpisodes } from "./StopFutureEpisodes";
import {
  coverage,
  dropped,
  missingEpisodes,
  preserveAdditions,
  type RemovalJob,
  stageRemoval,
} from "./selection";

function ordered(members: TitleMember[]) {
  return members
    .flatMap(({ title, position }) => (title?.id ? [{ title, position, id: title.id }] : []))
    .sort((a, b) => (a.position ?? Infinity) - (b.position ?? Infinity));
}

export function Series({ id }: { id: string }) {
  const { api, adult } = useSession();
  const { choosing, ready, selection } = useTitleRequests();
  const [removals, setRemovals] = useState<RemovalJob[]>([]);
  const [picks, setPicks] = useState<Picks>(new Map());
  const section = useRef<HTMLElement>(null);
  useEffect(() => {
    if (choosing) {
      section.current?.focus({ preventScroll: true });
      section.current?.scrollIntoView({ block: "start" });
    } else {
      setPicks(new Map());
      setRemovals([]);
    }
  }, [choosing]);
  const result = useQuery({
    queryKey: ["seasons", id, adult],
    queryFn: ({ signal }) => api.discovery.listSeasons({ adult, seriesId: id }, { signal }),
  });
  const seasons = ordered(result.data?.seasons ?? []);
  const managing = !!selection?.selected.length;
  const parents = seasons.length ? seasons.map((s) => s.id) : [id];
  const members = useQueries({
    queries: parents.map((parentId) => ({
      queryKey: ["episodes", parentId, adult],
      enabled: result.isSuccess && choosing && (managing || picks.get(parentId) instanceof Set),
      queryFn: ({ signal }) => api.discovery.listEpisodes({ adult, parentId }, { signal }),
    })),
  });
  const groups = new Map(
    parents.map((key, i) => [
      key,
      members[i]?.data?.episodes.flatMap(({ title }) => (title?.id ? [title.id] : [])) ?? [],
    ]),
  );
  const saved = new Set(selection?.selected.map((row) => row.mediaId));

  const removed = new Set(removals.flatMap(dropped));
  const kept = new Set([...saved].filter((key) => !removed.has(key)));

  if (result.isPending) return <Skeleton height="4rem" />;
  if (!result.data)
    return (
      <RequestError title="Can’t load seasons" pending={result.isFetching} retry={result.refetch} />
    );

  const special = ({ title, position }: (typeof seasons)[number]) =>
    title.kind === TitleKind.SPECIALS || position === 0;
  seasons.sort((a, b) => Number(special(a)) - Number(special(b)));
  const first = seasons[0];

  const heading = managing ? "Choose episodes to keep" : "Choose what to download";
  const whole = picks.get(id) === "all";
  const ids = targets(picks);
  const seasonIds = seasons.map((season) => season.id);
  const expanded = expandSeries(picks, id, seasonIds);
  const allIds = [...groups.values()].flat();
  const complete = members.every((result) => result.isSuccess);
  const everySeason = parents.every(
    (key) => coverage(groups.get(key) ?? [], kept, expanded.get(key)).checked,
  );
  const allChecked = whole || everySeason;
  const groupDraft = [...expanded.values()].includes("all");
  const partial = !allChecked && (kept.size > 0 || ids.length > 0);

  function editSaved(episodeIds: string[], checked: boolean, draft = picks) {
    const next = stageRemoval(removals, selection?.selected ?? [], episodeIds, checked);
    setRemovals(next);
    if (!checked && next.length) {
      const scope = new Set(next.flatMap((item) => item.affectedMediaIds));
      setPicks(preserveAdditions(expandSeries(draft, id, seasonIds), groups, saved, scope));
    } else setPicks(draft);
  }

  function editGroup(key: string, episodeIds: string[], checked: boolean) {
    const base = key === id ? new Map() : expanded;
    const needsDownload = !episodeIds.length || episodeIds.some((episode) => !saved.has(episode));
    editSaved(episodeIds, checked, toggleGroup(base, key, checked && needsDownload));
  }

  function episodes(parent: string) {
    return (
      <EpisodeChoices
        id={parent}
        removed={removed}
        onRemove={(episode, checked) => editSaved([episode], checked)}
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
                editGroup(id, allIds, checked);
              }}
            />
          </div>
          <span className={styles.detail}>Whole seasons and series include future episodes.</span>
        </div>
      )}
      {first ? (
        <Accordion
          items={seasons.map(({ title, id }) => {
            const following = !choosing && selection?.futureSeasonIds.includes(id);
            const picked = expanded.get(id);
            const episodeIds = groups.get(id) ?? [];
            const state = coverage(episodeIds, kept, picked);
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
                      editGroup(id, episodeIds, checked);
                    }}
                  />
                </div>
              ),
              label: (
                <span className={styles.summary}>
                  {title.displayTitle}
                  {following && <small>Includes new episodes</small>}
                  {choosing && state.count > 0 && (
                    <small>
                      {state.count} of {episodeIds.length} selected
                    </small>
                  )}
                </span>
              ),
              content: (
                <>
                  {following && (
                    <div className={styles.tools}>
                      <span className={styles.detail}>New episodes download automatically.</span>
                      <StopFutureEpisodes scope="season" id={id} name={title.displayTitle} />
                    </div>
                  )}
                  {episodes(id)}
                </>
              ),
            };
          })}
        />
      ) : (
        episodes(id)
      )}
      {choosing && (
        <DraftBar
          id={id}
          missing={missingEpisodes(expanded, groups, saved)}
          picks={picks}
          setPicks={setPicks}
          removals={removals}
          setRemovals={setRemovals}
        />
      )}
    </section>
  );
}
