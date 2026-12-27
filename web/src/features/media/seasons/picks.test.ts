import { expect, it } from "@rstest/core";
import { expandSeries, remaining, targets, toggleEpisode, toggleGroup } from "./picks";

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
