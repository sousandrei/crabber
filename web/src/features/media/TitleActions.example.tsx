import { ChartNoAxesColumn, Download } from "lucide-react";
import { useState } from "react";
import { exampleLanguages } from "../../../.storybook/languages";
import { Button } from "../../components/Button/Button";
import { Progress } from "../../components/Progress/Progress";
import { defaults } from "./options/DownloadFields";
import { DownloadOptions } from "./options/DownloadOptions";
import styles from "./TitleDetails.stories.module.css";

export function TitleActions({ title }: { title: string }) {
  const [preferences, setPreferences] = useState(defaults);
  const [started, setStarted] = useState(false);
  const [showProgress, setShowProgress] = useState(false);

  if (started)
    return (
      <div className={styles.fields}>
        <div className={styles.buttons}>
          <Button
            variant="secondary"
            aria-expanded={showProgress}
            onClick={() => setShowProgress(!showProgress)}
          >
            <ChartNoAxesColumn aria-hidden />
            {showProgress ? "Hide progress" : "View progress"}
          </Button>
          <Button
            variant="ghost"
            onClick={() => {
              setStarted(false);
              setShowProgress(false);
            }}
          >
            Cancel
          </Button>
        </div>
        <div role="status">Downloading · 42% · Preview only</div>
        {showProgress && <Progress label={`Downloading ${title}`} value={42} />}
      </div>
    );

  return (
    <div className={styles.buttons}>
      <Button onClick={() => setStarted(true)}>
        <Download aria-hidden />
        Download
      </Button>
      <DownloadOptions languages={exampleLanguages} value={preferences} onChange={setPreferences} />
    </div>
  );
}
