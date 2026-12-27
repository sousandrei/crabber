// A whole collection includes future releases. Explicit episode IDs never do.
export type Picks = Map<string, "all" | Set<string>>;

export function toggleGroup(current: Picks, id: string, checked: boolean) {
  const next = new Map(current);
  if (checked) next.set(id, "all");
  else next.delete(id);
  return next;
}

export function toggleEpisode(
  current: Picks,
  parent: string,
  ids: string[],
  episode: string,
  checked: boolean,
) {
  const next = new Map(current);
  const picked = current.get(parent);
  const episodes = new Set(picked === "all" ? ids : picked);
  if (checked) episodes.add(episode);
  else episodes.delete(episode);
  if (episodes.size) next.set(parent, episodes);
  else next.delete(parent);
  return next;
}

export function targets(picks: Picks) {
  return [...picks].flatMap(([id, selected]) => (selected === "all" ? [id] : [...selected]));
}

export function expandSeries(current: Picks, series: string, seasons: string[]): Picks {
  if (!seasons.length || current.get(series) !== "all") return current;
  return new Map(seasons.map((id) => [id, "all"]));
}

export function remaining(current: Picks, target: string) {
  const next = new Map(current);
  next.delete(target);
  for (const [parent, items] of current) {
    if (items !== "all" && items.has(target)) return toggleEpisode(next, parent, [], target, false);
  }
  return next;
}

export function summary(picks: Picks, series: string) {
  if (picks.get(series) === "all") return "Whole series";
  let seasons = 0;
  let episodes = 0;
  for (const pick of picks.values()) {
    if (pick === "all") seasons++;
    else episodes += pick.size;
  }
  return (
    [
      seasons ? `${seasons} season${seasons === 1 ? "" : "s"}` : "",
      episodes ? `${episodes} episode${episodes === 1 ? "" : "s"}` : "",
    ]
      .filter(Boolean)
      .join(" · ") || "Nothing selected"
  );
}
