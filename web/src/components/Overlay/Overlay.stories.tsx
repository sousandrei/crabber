import type { Meta, StoryObj } from "@storybook/react";
import { Download, Layers, SlidersHorizontal, Trash2 } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Button } from "../Button/Button";
import { Select } from "../Select/Select";
import { AlertDialog } from "./AlertDialog";
import { Dialog, DialogClose } from "./Dialog";
import styles from "./Overlay.stories.module.css";
import { Sheet, SheetClose } from "./Sheet";

export default { title: "Controls/Overlays" } satisfies Meta;

const options = (labels: string[]) => labels.map((label) => ({ label, value: label }));
const qualities = options(["720p", "1080p", "4K", "Max"]);
const languages = options(["Original", "English", "Español", "Français", "Português"]);
const fallbacks = options([
  "Wait for selected quality",
  "Accept lower quality",
  "Accept lower quality and upgrade",
]);
const defaults = { quality: "1080p", language: "Original", fallback: "Accept lower quality" };

function DownloadOptions({
  sheet,
  treatment,
  report,
}: {
  sheet?: boolean;
  treatment?: string;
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
        <div className={styles.pair} data-treatment={treatment}>
          <Close render={<Button variant="secondary">Cancel</Button>} />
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
        </div>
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

function Examples() {
  const [message, setMessage] = useState("Preview only. No files will be downloaded or deleted.");
  return (
    <Board title="Dialogs & sheets">
      <Row title="Dialog">
        <DownloadOptions report={setMessage} />
      </Row>
      <Row title="Alert dialog">
        <AlertDialog
          title="Delete the entire season?"
          description="These episodes were downloaded together. Removing one deletes all eight files and stops seeding."
          confirmLabel="Delete season"
          onConfirm={() => setMessage("Deletion confirmed in preview only. No files were removed.")}
          trigger={
            <Button variant="danger">
              <Trash2 aria-hidden />
              Delete episode
            </Button>
          }
        >
          <div className={styles.pack}>
            <Layers size={22} aria-hidden />
            <div>
              <strong>The Bear · Season 1</strong>
              <span>Episodes 1–8 · 12.4 GB</span>
            </div>
          </div>
        </AlertDialog>
      </Row>
      <Row title="Bottom sheet">
        <DownloadOptions sheet report={setMessage} />
      </Row>
      <p role="status">{message}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };
const treatments = ["Soft corners", "Pills", "Quiet cancel"];

function ButtonPairs() {
  const [message, setMessage] = useState("Open each dialog to compare the actions in context.");
  return (
    <Board title="Dialog actions">
      {treatments.map((name, index) => (
        <Row key={name} title={`${"ABC"[index]} · ${name}`}>
          <div className={styles.preview}>
            <div className={styles.pair} data-treatment={name}>
              <Button variant="secondary" onClick={() => setMessage("Cancelled")}>
                Cancel
              </Button>
              <Button onClick={() => setMessage("Preview only. No files were downloaded.")}>
                <Download aria-hidden />
                Download
              </Button>
            </div>
            <DownloadOptions report={setMessage} treatment={name} />
          </div>
        </Row>
      ))}
      <p role="status">{message}</p>
    </Board>
  );
}

export const ButtonComparison: StoryObj = { render: () => <ButtonPairs /> };
