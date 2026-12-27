import { ChartNoAxesColumn, Download, SlidersHorizontal } from "lucide-react";
import { useState, useSyncExternalStore } from "react";
import { Button } from "../../components/Button/Button";
import { Sheet, SheetClose } from "../../components/Overlay/Sheet";
import { Popover } from "../../components/Popover/Popover";
import { Progress } from "../../components/Progress/Progress";
import { Select } from "../../components/Select/Select";
import styles from "./TitleDetails.stories.module.css";

const choices = (labels: string[]) => labels.map((label) => ({ label, value: label }));
const qualities = choices(["720p", "1080p", "4K", "Max"]);
const languages = choices(["Original", "English", "Español", "Français", "Português"]);
const retention = choices(["Use library settings", "Keep forever"]);

const phone = window.matchMedia("(max-width: 780px)");
function subscribe(callback: () => void) {
  phone.addEventListener("change", callback);
  return () => phone.removeEventListener("change", callback);
}

export function TitleActions({ title }: { title: string }) {
  const mobile = useSyncExternalStore(subscribe, () => phone.matches);
  const Panel = mobile ? Sheet : Popover;
  const [quality, setQuality] = useState("1080p");
  const [language, setLanguage] = useState("Original");
  const [keep, setKeep] = useState("Use library settings");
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
      <Panel
        title="Download options"
        trigger={
          <Button variant="ghost">
            <SlidersHorizontal aria-hidden />
            {quality} · {language}
          </Button>
        }
      >
        <div className={styles.fields}>
          <Select label="Quality" value={quality} options={qualities} onValueChange={setQuality} />
          <Select label="Audio" value={language} options={languages} onValueChange={setLanguage} />
          <Select label="Retention" value={keep} options={retention} onValueChange={setKeep} />
          {mobile && <SheetClose render={<Button>Done</Button>} />}
        </div>
      </Panel>
    </div>
  );
}
