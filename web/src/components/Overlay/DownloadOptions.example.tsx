import { Download, SlidersHorizontal } from "lucide-react";
import { useState } from "react";
import { exampleLanguages } from "../../../.storybook/languages";
import { DownloadFields, defaults } from "../../features/media/options/DownloadFields";
import { Button } from "../Button/Button";
import { Dialog, DialogClose } from "./Dialog";
import { Sheet, SheetClose } from "./Sheet";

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
            onClick={() => report(`Dune · ${draft.quality} · ${draft.language}`)}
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
      <DownloadFields languages={exampleLanguages} value={draft} onChange={setDraft} />
    </Panel>
  );
}
