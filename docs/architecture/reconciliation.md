# Background execution and reconciliation

Crabber compares [what the user wants](../PLAN.md#what-the-user-wants) with the latest known state of the affected media. SQLite holds durable state. Tokio tasks perform the work. A task can disappear on restart without losing the user's selection or the work still due.

## Check the smallest useful scope

| Trigger | Work |
| --- | --- |
| User changes a selection | Immediately check the affected movie, episode, season or series. |
| Download client reports a change | Look up that job and the titles it covers. A season pack needs one client check. |
| A release or retry becomes due | Recheck the item whose deadline arrived. |
| A view opens or becomes visible | Show cached state and immediately refresh the statuses on screen. |
| Infrequent full check | Cover all managed items in batches. Reuse known state and avoid rebuilding the metadata catalog. |

Use the same logic at each scope. Widen a check only when the change affects other items, such as episodes sharing a download. Retrieving progress for one episode does not require refreshing series metadata or searching indexers.

## Events and polling

Prefer provider notifications or webhooks when available. Map a notification to the affected item or job. A disk event can prompt a check of a known file. A file appearing or disappearing alone does not establish completion or user intent.

Handle changes with direct calls by default. Publish an [internal event](internal-communication.md#when-to-publish-an-event) only for a concrete independent consumer.

When a client cannot push progress, poll active jobs infrequently in the background. Increase refresh frequency for visible active jobs. Share a refresh across viewers. When the last interested view closes, return to background frequency. Stop progress polling when the transfer finishes. See the [qBittorrent schedule](../features/qbittorrent.md#progress).

Send changes over the [Connect RPC stream](../features/http-server.md#live-updates). A percentage change updates the UI. A transition such as completion can also trigger a Jellyfin availability check. A UI refresh never changes the user's selection.

## Recovery

Keep the current selection, client job IDs, pending work and next check times in [SQLite](../features/database.md). On startup, resume unfinished work and restore timers. Check the client before repeating a submission whose outcome is uncertain. Recheck current intent before acting on delayed events.

Keep background checks running without an open UI. A missed notification or an unavailable filesystem watcher should delay detection at most, never leave a job permanently stuck.

During a full check, compare managed records with client jobs, known paths and Jellyfin state. Repair stale space reservations, missing [expiry deadlines](../features/retention.md#scheduling) and unfinished work through the same targeted checks. An unreachable client or storage folder leaves the result unknown. Retry before treating anything as missing. Never infer ownership from an unfamiliar file or job.
