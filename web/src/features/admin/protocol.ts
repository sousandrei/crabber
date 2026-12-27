export function protocol(kind?: string) {
  return kind === "nzbgeek" || kind === "newznab" ? "usenet" : "torrent";
}
