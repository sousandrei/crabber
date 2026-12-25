# Discovery metadata

## First browsing experience

The homepage has four rows, Trending movies, Trending series, Upcoming movies and Upcoming series. Use external lists without personalizing them from viewing or request history. Row order is a UI detail.

Search as the user types. Wait for a brief pause before querying providers concurrently, then show combined results below the search field. Enter skips the delay and runs the current search immediately. Ignore stale responses after a query or mode change. Leave genre, age range and other filters out of the first version.

Anime appears alongside other movies and series. Adult content is disabled by default. When an [administrator enables it](access.md#roles), offer a separate adult mode. Regular browsing and search exclude adult titles. Switching modes changes both the homepage and search to adult content only. Keep cached results separate by mode.

## Title details and actions

Prefer the original title in its original language. If missing, use the title the provider supplies. Skip automatic localization.

Put the primary action, current status and a few facts such as year, runtime and rating near the title. Keep artwork compact and the synopsis short. Show seasons and episodes where relevant. Keep quality, language and retention choices within reach. Leave out cast lists, studio sections and long editorial content.

| State | Primary action |
| --- | --- |
| Available to download | Download |
| Waiting for release | Cancel |
| Searching | Cancel |
| Downloading | View progress |
| Processing | View progress |
| Available in Jellyfin | Watch |
| Insufficient storage | Review cleanup |
| Failed | Retry |

Offer Delete for [managed downloads](file-storage.md#removal-by-download). After expiry and removal, return to Download. Watch opens Jellyfin.

## Providers

Users can search without installing Radarr or Sonarr. Each catalog has a primary metadata provider.

| Catalog | Primary provider |
| --- | --- |
| Movies | Radarr Metadata |
| Series | Sonarr Skyhook |
| Anime, including adult anime | AniList |
| Adult movies and scenes | Whisparr Metadata |

Use the primary provider's values when sources disagree. Query another provider only to fill important gaps, such as missing artwork or episode information. Keep theatrical, digital and physical release dates separate.

Direct TMDB access is optional and limited to homepage discovery. Users can supply their own key for trending and upcoming feeds. Crabber ships without a key and works without one.

## Media and collections

A media unit is one watchable item, such as a movie, episode, special or scene. A collection groups media units or other collections. A franchise can contain movies directly. A series can contain episodes directly or group them into seasons. Collection type determines which relationships are supported. Membership must never form a cycle.

An item can belong to multiple collections. Record its position on each membership so different orderings can refer to the same item. Each unit has [one shared selection](../PLAN.md#what-the-user-wants) across all its collections.

Keep audience classification independent of format. Selection, acquisition and cleanup use the same logic across catalogs. Jellyfin remains authoritative for library availability and playback.

## Identity and matching

Give each media unit and collection a stable UUIDv7. Match records only when they share an exact [external identifier](database.md#external-identifiers) from the same identifier system and their media types are compatible. Similar titles, years and runtimes are insufficient. A provider linking a movie to a series does not make them the same work.

When identifiers conflict or a match is ambiguous, keep the records separate and log the discrepancy. Search can show both results without asking the user to resolve them. A metadata refresh preserves existing identities and selections.

## Cache

| Data | Storage | Freshness |
| --- | --- | --- |
| Trending lists | SQLite | 6 hours |
| Search results | SQLite | 30 minutes |
| Movie and series details | SQLite | 24 hours |
| Posters and backgrounds | Bounded filesystem cache | 7 days |

Store normalized metadata only. Show cached results immediately and refresh stale entries in the background. Preserve the previous data when a refresh fails.

## Implementation checks

Confirm third-party usage terms and access limits for the hosted services before depending on them for distribution. Verify search, stable identifiers, season and episode details, and upcoming releases. The local application API specifications cover different endpoints.

Verify each homepage feed separately. The reference clients confirm trending movies. Trending series and both upcoming lists still need verification. An upcoming status on a known series does not supply a list of upcoming series.

## Reference implementations

[Seerr discovery](https://github.com/seerr-team/seerr/blob/324893f75b22a1d5821d4dc8e39b2de3d8bd5771/server/routes/discover.ts) uses TMDB trending lists for movies, series or both. Its [search](https://github.com/seerr-team/seerr/blob/324893f75b22a1d5821d4dc8e39b2de3d8bd5771/server/routes/search.ts) also uses TMDB. Radarr's movie client exposes a TMDB trending list. Sonarr's Skyhook client supports series lookup by TMDB ID but has no corresponding trending method.

| Area | Source observed |
| --- | --- |
| Movies | [Radarr client](https://github.com/Radarr/Radarr/blob/720d80b20953406f8c71c3b62564606d6f52092c/src/NzbDrone.Core/MetadataSource/SkyHook/SkyHookProxy.cs) uses Radarr Metadata with TMDB IDs. |
| Series | [Sonarr client](https://github.com/Sonarr/Sonarr/blob/f8e9c8e6c363f4d8a225332f772afcff858f1109/src/NzbDrone.Core/MetadataSource/SkyHook/SkyHookProxy.cs) uses Skyhook with TVDB IDs. |
| Anime | [Shoko](https://docs.shokoanime.com/shoko-server/concepts/metadata-sources) bases series and episodes on AniDB. [Animarr](https://github.com/Zartagoth/Animarr/blob/v5-develop/src/NzbDrone.Core/MetadataSource/SkyHook/SkyHookProxy.cs) includes Skyhook lookups with AniList and MyAnimeList identifiers. |
| Adult anime | [Xpoteka/Hentarr](https://github.com/Xpoteka/Hentarr/blob/v5-develop/src/NzbDrone.Core/MetadataSource/AniList/AniListMetadataProxy.cs) queries AniList with an adult filter. |
| Adult movies and scenes | [Whisparr Eros](https://github.com/Whisparr/Whisparr-Eros/blob/eros-develop/src/NzbDrone.Core/MetadataSource/SkyHook/SkyHookProxy.cs) uses Whisparr's hosted metadata API with TMDB, ThePornDB and StashDB identifiers. |
