import { Search } from "lucide-react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ConnectionEditor } from "./ConnectionEditor";
import { Row } from "./ConnectionRow";
import type { ConnectionProps } from "./Connections";
import styles from "./Connections.module.css";
import { SectionHeading } from "./FieldHelp";
import { IndexerFields, indexerChange, kinds, type SourceDraft } from "./IndexerFields";
import { type Draft, settingsError } from "./SaveSettings";
import { useTorrentSites } from "./useTorrentSites";

export function Indexers({
  settings,
  draft,
  setDraft,
  saving,
  protocols,
  wizard,
}: ConnectionProps & { protocols?: { torrent: boolean; usenet: boolean } }) {
  const { api } = useSession();
  const pending = draft.sources ?? [];
  const catalog = useTorrentSites(
    Object.values(settings.sourceKinds).includes("cardigann") ||
      pending.some((s) => s.kind === "cardigann"),
  );
  const removed = draft.removeSources ?? [];
  const ids = new Set([...Object.keys(settings.sourceKinds), ...pending.map((s) => s.id ?? "")]);
  function update(id: string, source?: SourceDraft, remove = false) {
    const sources = pending.filter((s) => s.id !== id);
    if (source) sources.push(source);
    const removeSources = removed.filter((value) => value !== id);
    if (remove) removeSources.push(id);
    const next: Draft = { ...draft, sources, removeSources };
    if (!sources.length) delete next.sources;
    if (!removeSources.length) delete next.removeSources;
    return setDraft(next);
  }
  async function test(data: FormData, signal: AbortSignal, editing?: string) {
    const source = indexerChange(data);
    if (!source.id) return "Choose a torrent site or enter an indexer ID.";
    if (!editing && ids.has(source.id)) return "That indexer already exists. Edit it instead.";
    try {
      await api.setup.testIndexer(
        { source, flaresolverrUrl: draft.flaresolverrUrl },
        { signal, timeoutMs: 90_000 },
      );
      return undefined;
    } catch (error) {
      return settingsError(error);
    }
  }

  function apply(data: FormData, editing?: string) {
    const source = indexerChange(data);
    if (!source.id) return "Choose a torrent site or enter an indexer ID.";
    if (!editing && ids.has(source.id))
      return "That ID is already in use. Edit the existing indexer instead.";
    return update(source.id, source);
  }
  return (
    <>
      <div className={styles.indexerHeader}>
        <SectionHeading
          icon={Search}
          title="Indexers"
          text="Indexers find releases for your torrent or Usenet client. Some torrent sites also require FlareSolverr for browser verification."
        />
        <div>
          <ConnectionEditor
            name="Add indexer"
            button="Add indexer"
            disabled={saving}
            action={wizard ? "Apply" : "Save"}
            test={test}
            apply={(data) => apply(data)}
          >
            <IndexerFields protocols={protocols} />
          </ConnectionEditor>
        </div>
      </div>
      {[...ids].map((id) => {
        const kind = settings.sourceKinds[id];
        const change = pending.find((item) => item.id === id);
        const existing = change ?? { id, kind, flaresolverr: settings.solverSources.includes(id) };
        const name =
          existing.kind === "cardigann"
            ? (catalog.data?.find((site) => site.id === id)?.name ?? id)
            : existing.kind === "nzbgeek" && id === "nzbgeek"
              ? "NZBGeek"
              : id;
        const removing = removed.includes(id);
        const detail =
          kinds.find((item) => item.value === existing.kind)?.label ?? existing.kind ?? id;
        return (
          <Row
            name={name}
            key={id}
            changed={!!change || removing}
            configured={!!kind}
            detail={removing ? "Will be removed" : detail}
            lock={settings.managedBy[`indexers.sources.${id}`]}
          >
            <div className={styles.actions}>
              {wizard ? (
                <Button
                  disabled={saving}
                  variant="ghost"
                  onClick={() => update(id, undefined, !removing && !!kind)}
                >
                  {removing ? "Undo" : "Remove"}
                </Button>
              ) : (
                <ConnectionEditor
                  name={`Remove ${name}?`}
                  button="Remove"
                  action="Remove"
                  disabled={saving}
                  description="Crabber will stop searching this indexer."
                  apply={() => update(id, undefined, true)}
                />
              )}
              {!removing && (
                <ConnectionEditor
                  name={name}
                  button="Edit"
                  disabled={saving}
                  description={
                    kind ? "Re-enter any required credentials to replace this indexer." : undefined
                  }
                  action={wizard ? "Apply" : "Save"}
                  test={(data, signal) => test(data, signal, id)}
                  apply={(data) => apply(data, id)}
                >
                  <IndexerFields existing={existing} />
                </ConnectionEditor>
              )}
            </div>
          </Row>
        );
      })}
    </>
  );
}
