import { useQuery } from "@tanstack/react-query";
import { ArrowRight } from "lucide-react";
import { useMemo, useState } from "react";
import { useSession } from "../../api/context";
import type {
  GetSettingsResponse,
  GetSetupResponse,
} from "../../api/generated/crabber/v1/setup_pb";
import { Button } from "../../components/Button/Button";
import { Loading, RequestError } from "../../components/RequestState";
import layout from "../admin/Administration.module.css";
import { Clients, Sources } from "../admin/Connections";
import { LibrarySettings, type PolicyDraft } from "../admin/LibrarySettings";
import type { Draft } from "../admin/SaveSettings";
import { plan, startStep } from "./plan";
import { Review } from "./Review";
import styles from "./Setup.module.css";
import { SetupPage } from "./SetupPage";
import { Storage } from "./Storage";

export function Wizard() {
  const { api, administrator, signOut } = useSession();
  const query = useQuery({
    queryKey: ["settings"],
    enabled: administrator,
    queryFn: ({ signal }) => api.setup.getSettings({}, { signal }),
  });
  if (!administrator)
    return (
      <SetupPage
        step={1}
        title="Administrator required"
        description="A Jellyfin administrator needs to finish setup before you can use Crabber."
      >
        <Button onClick={signOut}>Switch account</Button>
      </SetupPage>
    );
  if (query.isPending) return <Loading />;
  if (!query.data?.setup)
    return (
      <RequestError title="Can’t load setup" pending={query.isFetching} retry={query.refetch} />
    );
  return <Steps settings={query.data} setup={query.data.setup} />;
}

function Steps({ settings, setup }: { settings: GetSettingsResponse; setup: GetSetupResponse }) {
  const { signOut } = useSession();
  const [saving, setSaving] = useState(false);
  const [draft, setDraft] = useState<Draft>({});
  const [policy, setPolicy] = useState<PolicyDraft>({});
  const [step, setStep] = useState(() => startStep(settings, setup));

  const props = { settings, setup, draft, setDraft, saving };
  const { torrent, usenet, storage, clients, missing, solverRequired, ids } = plan(
    settings,
    setup,
    draft,
  );
  const needsSolver = solverRequired && !settings.flaresolverrConfigured && !draft.flaresolverrUrl;
  const valid =
    step === 2
      ? storage
      : step === 3
        ? clients
        : step === 4
          ? !missing.length && !needsSolver
          : true;
  const combined = useMemo(() => ({ ...draft, ...policy }), [draft, policy]);

  const pages = [
    ["Media storage", "Choose a folder Crabber can write to and Jellyfin can read."],
    [
      "Download clients",
      "Connect one or both services. You can add another later in Administration.",
    ],
    [
      "Find releases",
      needsSolver
        ? "Connect FlareSolverr for the selected torrent site."
        : missing.length
          ? missing.length === 2
            ? "Add one torrent indexer and one Usenet indexer."
            : `Add a ${missing[0]} indexer to search for releases.`
          : "Your download clients have matching sources.",
    ],
    [
      "Library preferences",
      "Downloads start at 1080p with original audio. You can change these choices for each title.",
    ],
    ["Review setup", "Check the settings for your shared library before opening Discover."],
  ] as const;
  const [title, description] = pages[step - 2] ?? pages[0];

  function go(next: number) {
    setStep(next);
    window.scrollTo(0, 0);
    requestAnimationFrame(() =>
      document.getElementById("setup-title")?.focus({ preventScroll: true }),
    );
  }

  return (
    <SetupPage step={step} title={title} description={description}>
      {step === 2 && <Storage {...props} />}
      {step === 3 && (
        <section className={layout.section}>
          <Clients {...props} clientHeading="h2" />
          {torrent && !storage && (
            <p role="status">Go back to choose a media folder for torrents.</p>
          )}
        </section>
      )}
      {step === 4 && (
        <section className={layout.section}>
          <Sources {...props} protocols={{ torrent, usenet }} />
        </section>
      )}
      {step === 5 && (
        <div className={styles.preferences}>
          <LibrarySettings
            setup={setup}
            managed={settings.managedBy}
            draft={policy}
            setDraft={setPolicy}
            saving={saving}
            setupOnly
          />
        </div>
      )}
      {step === 6 ? (
        <Review {...props} draft={combined} ids={ids} setSaving={setSaving} back={() => go(5)} />
      ) : (
        <div className={styles.actions}>
          {step === 2 ? (
            <Button variant="ghost" onClick={signOut}>
              Sign out
            </Button>
          ) : (
            <Button variant="ghost" onClick={() => go(step - 1)}>
              Back
            </Button>
          )}
          <Button disabled={!valid} onClick={() => go(step + 1)}>
            {step === 5 ? "Review setup" : "Continue"}
            <ArrowRight aria-hidden />
          </Button>
        </div>
      )}
    </SetupPage>
  );
}
