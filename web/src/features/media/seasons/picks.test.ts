import { create } from "@bufbuild/protobuf";
import { expect, it } from "@rstest/core";
import { SelectedMediaSchema } from "../../../api/generated/crabber/v1/selection_pb";
import { expandSeries, remaining, targets, toggleEpisode, toggleGroup } from "./picks";
import {
  coverage,
  dropped,
  missingEpisodes,
  preserveAdditions,
  removalJobs,
  stageRemoval,
} from "./selection";

it("reconciles saved episodes with draft additions without re-requesting a deleted pack", () => {
  const groups = new Map([
    ["one", ["a", "b", "c"]],
    ["two", ["d", "e"]],
  ]);
  const saved = new Set(["a", "d", "e"]);
  const draft = expandSeries(toggleGroup(new Map(), "series", true), "series", [...groups.keys()]);
  const next = preserveAdditions(draft, groups, saved, new Set(["a", "d"]));
  expect(targets(next)).toEqual(["b", "c"]);
  expect(coverage(["a", "b", "c"], saved, next.get("one")).checked).toBe(true);
  expect(coverage(["a", "b", "c"], new Set(["e"]), next.get("one")).indeterminate).toBe(true);
  expect(coverage(["d", "e"], saved).checked).toBe(true);
});

it("reviews a shared pack once and retains independent jobs from the same request", () => {
  const rows = ["a", "b", "c"].map((mediaId) =>
    create(SelectedMediaSchema, {
      mediaId,
      acquisitionId: "season",
      downloadId: mediaId === "c" ? "single" : "pack",
      affectedMediaIds: mediaId === "c" ? ["c"] : ["a", "b", "extra"],
    }),
  );
  const jobs = removalJobs(rows, ["a", "b", "c"]);
  expect(jobs.map((job) => job.affectedMediaIds)).toEqual([["a", "b", "extra"], ["c"]]);
});

it("replaces a season with only its remaining episodes without losing other seasons", () => {
  const seasons = toggleGroup(toggleGroup(new Map(), "s1", true), "s2", true);
  const ids = ["first", "second"];
  const partial = toggleEpisode(seasons, "s1", ids, "first", false);
  expect(targets(partial)).toEqual(["second", "s2"]);
  expect(targets(seasons)).toEqual(["s1", "s2"]);
  const explicit = toggleEpisode(partial, "s1", ids, "first", true);
  expect(targets(explicit)).toEqual(["second", "first", "s2"]);
  expect(targets(toggleGroup(explicit, "s1", true))).toEqual(["s1", "s2"]);
});
it("splits a whole series before dropping an episode and retains only unsent targets after a partial request", () => {
  const all = toggleGroup(new Map(), "show", true);
  const expanded = expandSeries(all, "show", ["s1", "s2"]);
  const picks = toggleEpisode(expanded, "s1", ["a", "b"], "a", false);
  expect(targets(picks)).toEqual(["b", "s2"]);
  expect(targets(remaining(picks, "b"))).toEqual(["s2"]);
  expect(targets(all)).toEqual(["show"]);
});

it("can keep one episode from a staged pack without restoring the rest or another job", () => {
  const rows = ["s1", "s2", "single"].map((mediaId) =>
    create(SelectedMediaSchema, {
      mediaId,
      downloadId: mediaId === "single" ? "single" : "pack",
      affectedMediaIds: mediaId === "single" ? ["single"] : ["s1", "s2"],
    }),
  );
  const staged = stageRemoval([], rows, ["s1", "single"], false);
  const again = stageRemoval(staged, rows, ["s2"], false);
  expect(again).toHaveLength(2);
  const narrowed = stageRemoval(again, rows, ["s2"], true);
  expect(narrowed.flatMap(dropped)).toEqual(["s1", "single"]);
  expect(narrowed[0]?.retained).toEqual(["s2"]);
  expect(stageRemoval(narrowed, rows, ["s2"], false).flatMap(dropped)).toEqual([
    "s1",
    "s2",
    "single",
  ]);
  expect(stageRemoval(narrowed, rows, ["s1"], true).flatMap(dropped)).toEqual(["single"]);
  expect(stageRemoval(staged, rows, ["s1", "s2", "single"], true)).toEqual([]);
});
it("counts only missing episodes while preserving the season subscription", () => {
  const groups = new Map([["season", ["pilot", "two", "three"]]]);
  const picks = toggleGroup(new Map(), "season", true);
  expect(missingEpisodes(picks, groups, new Set(["pilot"]))).toEqual(["two", "three"]);
  expect(targets(picks)).toEqual(["season"]);
});
