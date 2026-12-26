import { Download, SlidersHorizontal } from "lucide-react";
import { useState } from "react";
import { Button } from "../Button/Button";
import { Select } from "../Select/Select";
import { Dialog, DialogClose } from "./Dialog";
import styles from "./Overlay.stories.module.css";
import { Sheet, SheetClose } from "./Sheet";

const options = (labels: string[]) => labels.map((label) => ({ label, value: label }));
const qualities = options(["720p", "1080p", "4K", "Max"]);
const languages = options(["Original", "English", "Español", "Français", "Português"]);
const fallbacks = options([
  "Wait for selected quality",
  "Accept lower quality",
  "Accept lower quality and upgrade",
]);
const defaults = { quality: "1080p", language: "Original", fallback: "Accept lower quality" };

export function DownloadOptions({
  sheet,
  report,
}: {
  sheet?: boolean;
  report: (message: string) => void;
}) {
  const Panel = sheet ? Sheet : Dialog;
  const Close = sheet ? SheetClose : DialogClose;
  const [draft, setDraft] = useState(defaults);

  return (
    <Panel
      title="Download options"
      description="Dune · 2021"
      trigger={
        <Button variant="secondary" onClick={() => setDraft(defaults)}>
          <SlidersHorizontal aria-hidden />
          Open {sheet ? "sheet" : "dialog"}
        </Button>
      }
      actions={
        <>
          <Close render={<Button variant="ghost">Cancel</Button>} />
          <Close
            onClick={() =>
              report(`Dune · ${draft.quality} · ${draft.language} · ${draft.fallback}`)
            }
            render={
              <Button>
                <Download aria-hidden />
                Download
              </Button>
            }
          />
        </>
      }
    >
      <div className={styles.fields}>
        <Select
          label="Quality"
          value={draft.quality}
          options={qualities}
          onValueChange={(quality) => setDraft({ ...draft, quality })}
        />
        <Select
          label="Audio language"
          value={draft.language}
          options={languages}
          onValueChange={(language) => setDraft({ ...draft, language })}
        />
        <Select
          label="If unavailable"
          value={draft.fallback}
          options={fallbacks}
          onValueChange={(fallback) => setDraft({ ...draft, fallback })}
        />
      </div>
    </Panel>
  );
}
