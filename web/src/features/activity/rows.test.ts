import { create } from "@bufbuild/protobuf";
import { expect, it } from "@rstest/core";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import { DownloadSchema } from "../../api/generated/crabber/v1/download_pb";
import {
  ActivityUnitSchema,
  CleanupDownloadSchema,
  ReplacementHistorySchema,
} from "../../api/generated/crabber/v1/selection_pb";
import { cleanupChoices } from "./cleanupChoices";
import { recentDownloads } from "./recent";
import { activityRows, canRetrySearch, groupHistory, retryableSearches } from "./rows";

function episode(n: number) {
  return create(ActivityUnitSchema, {
    mediaId: String(n),
    acquisitionId: "season",
    season: 1,
    episode: n,
    title: { id: "series", kind: TitleKind.SERIES, displayTitle: "Series" },
  });
}

it("splits a season request by transfer ownership without filling gaps or duplicating episodes", () => {
  const pack = create(DownloadSchema, {
    id: "pack",
    mediaIds: ["3", "1"],
    progress: { fraction: 0.7, state: "downloading" },
  });
  const rows = activityRows([episode(1), episode(2), episode(3)], [pack], false);
  expect(rows.map((r) => [r.item.state, r.item.subtitle])).toEqual([
    ["downloading", "Season 1 · 2 episodes"],
    ["waiting", "Season 1 · Episode 2"],
  ]);
});

it("keeps a completed pack until all episodes reach Jellyfin, including stalled uploads", () => {
  const pack = create(DownloadSchema, {
    id: "pack",
    mediaIds: ["2", "1"],
    progress: { fraction: 1, state: "stalledUP" },
  });
  const units = [{ ...episode(1), inJellyfin: true }, episode(2)];
  const [row] = activityRows(units, [pack], false);
  expect(row?.item).toMatchObject({
    state: "processing",
    message: "Adding to Jellyfin",
    subtitle: "Season 1 · Episodes 1–2",
  });
  const delayed = units.map((unit) => ({ ...unit, jellyfinDelayed: !unit.inJellyfin }));
  expect(activityRows(delayed, [pack], false)[0]?.item.state).toBe("attention");
  expect(
    activityRows(
      units.map((u) => ({ ...u, inJellyfin: true })),
      [pack],
      false,
    ),
  ).toEqual([]);
});

it("separates movies from episodes and prioritizes blocked work over release dates", () => {
  const movie = create(ActivityUnitSchema, {
    mediaId: "unit",
    title: { id: "catalog", kind: TitleKind.MOVIE },
    requiredBytes: 100n,
    freeBytes: 0n,
    releaseDate: "2099-01-01",
  });
  const rows = activityRows([episode(1), movie], [], false);
  expect(rows[0]?.item.state).toBe("attention");
  expect(rows[0]?.item.subtitle).toBeUndefined();
});

it("keeps client processing and failures visible even when the previous copy is playable", () => {
  const unit = { ...episode(1), inJellyfin: true };
  const job = create(DownloadSchema, {
    id: "new",
    mediaIds: ["1"],
    progress: { fraction: 1, state: "Extracting" },
  });
  expect(activityRows([unit], [job], false)[0]?.item.state).toBe("processing");
  const failed = create(DownloadSchema, {
    id: "new",
    mediaIds: ["1"],
    progress: { state: "Storage unavailable" },
  });
  expect(activityRows([unit], [failed], false)[0]?.item.state).toBe("attention");
});

it("keeps a shared replacement history on one row until every episode reaches Jellyfin", () => {
  const units = [episode(1), episode(2)];
  const history = create(ReplacementHistorySchema, {
    acquisitionId: "season",
    releases: [{ title: "previous" }],
  });
  const rows = units.flatMap((unit) =>
    activityRows(
      [unit],
      [create(DownloadSchema, { id: unit.mediaId, mediaIds: [unit.mediaId] })],
      false,
    ),
  );
  const result = groupHistory(units, [history], rows);
  expect(result.active.size).toBe(1);
  expect(result.completed).toHaveLength(0);
  expect(groupHistory(units, [history], []).completed).toHaveLength(0);
  const completed = units.map((unit) => ({ ...unit, inJellyfin: true }));
  expect(groupHistory(completed, [history], []).completed).toEqual([{ history, units: completed }]);
});

it("shows first-try packs once, until six hours after completion, without hiding active work", () => {
  const units = [episode(1), episode(2)].map((unit) => ({
    ...unit,
    completedDownloadId: "pack",
    completedClient: "SABnzbd",
    completedAt: 100n,
    inJellyfin: true,
  }));
  const until = 100000 + 6 * 3600000;
  const recent = recentDownloads(units, [], [], [], until - 1);
  expect(recent).toHaveLength(1);
  expect(recent[0]?.units).toHaveLength(2);
  expect(recentDownloads(units, [], [], [], until)).toHaveLength(0);
  const processing = create(DownloadSchema, {
    id: "pack",
    mediaIds: ["1", "2"],
    progress: { fraction: 1, state: "Extracting" },
  });
  expect(
    recentDownloads(units, [], activityRows(units, [processing], false), [], until - 1),
  ).toHaveLength(0);
  expect(
    recentDownloads(
      units.map((unit, i) => ({ ...unit, inJellyfin: i === 0 })),
      [],
      [],
      [],
      until - 1,
    ),
  ).toHaveLength(0);
});

it("only retries a scheduled search for released, unsubmitted media", () => {
  const now = Date.parse("2026-03-02T18:00:00Z");
  const pending = { ...episode(1), nextAttempt: BigInt(now / 1000 + 300) };
  expect(canRetrySearch(pending, now)).toBe(true);
  for (const change of [
    { submitted: true },
    { inJellyfin: true },
    { completedAt: 1n },
    { releaseDate: "2026-03-03" },
    { nextAttempt: BigInt(now / 1000) },
  ]) {
    expect(canRetrySearch({ ...pending, ...change }, now)).toBe(false);
  }
});

it("retries each acquisition once across split season rows", () => {
  const now = Date.parse("2026-03-02T18:00:00Z");
  const pending = { ...episode(1), nextAttempt: BigInt(now / 1000 + 300) };
  const rows = activityRows(
    [
      pending,
      { ...pending, mediaId: "2", season: 2 },
      { ...pending, mediaId: "3", acquisitionId: "other" },
      { ...pending, mediaId: "4", acquisitionId: "active", submitted: true },
    ],
    [],
    false,
  );
  expect([...retryableSearches(rows, now).keys()]).toEqual(["season", "other"]);
});

it("distinguishes an unusable match from an empty search and clears stale feedback during retry", () => {
  const waiting = { ...episode(1), nextAttempt: BigInt(Math.floor(Date.now() / 1000) + 300) };
  const status = (unit: typeof waiting) => activityRows([unit], [], false)[0]?.item;
  expect(status(waiting)).toMatchObject({
    message: expect.stringContaining("No matching download"),
  });
  const found = { ...waiting, matchUnavailable: true, incompleteSearch: true };
  expect(status(found)).toMatchObject({ message: expect.stringContaining("Found a match") });
  expect(status({ ...found, nextAttempt: 1n })).toMatchObject({
    message: "Searching for a download…",
  });
});

it("keeps swarm stats and alternative searches distinct from peer retries", () => {
  const unit = { ...episode(1), submitted: true, nextAttempt: 5000n };
  const progress = {
    state: "stalledDL",
    fraction: 0.891,
    availability: 0.89099997,
    seeds: 0,
    peers: 1,
    replacementAt: 2000n,
    nextRetryAt: 3000n,
  };
  function row(replacing: boolean) {
    const job = create(DownloadSchema, {
      id: "job",
      mediaIds: ["1"],
      progress: { ...progress, needsReplacement: replacing },
    });
    return activityRows([unit], [job], false)[0]?.item;
  }
  expect(row(false)).toMatchObject({
    state: "stalled",
    message: "89% available · 0 seeders · 1 peer",
    alternativeAt: 2000n,
  });
  expect(row(true)).toMatchObject({ alternativeAt: 5000n });
});

it("only offers early cleanup when the entire pack still belongs to the reviewed download", () => {
  const pack = create(CleanupDownloadSchema, {
    downloadId: "pack",
    mediaIds: ["1", "3"],
    estimatedBytes: 1200n,
  });
  const units = [episode(1), episode(3)];
  for (const unit of units) unit.completedDownloadId = "pack";
  const choices = cleanupChoices([pack], units);
  expect(choices).toHaveLength(1);
  expect(choices[0]?.label).toContain("Episode 1");
  expect(choices[0]?.label).toContain("Episode 3");
  expect(cleanupChoices([pack], units.slice(1))).toEqual([]);
  const replacement = { ...episode(1), completedDownloadId: "other" };
  expect(cleanupChoices([pack], [...units.slice(1), replacement])).toEqual([]);
});
