import type { Meta, StoryObj } from "@storybook/react";
import { Layers, Trash2 } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Button } from "../Button/Button";
import { AlertDialog } from "./AlertDialog";
import styles from "./Overlay.stories.module.css";
export default { title: "Components/Overlays/Alert Dialog", component: AlertDialog } satisfies Meta<
  typeof AlertDialog
>;
function Examples() {
  const [message, setMessage] = useState("Preview only. No files will be downloaded or deleted.");
  return (
    <Board title="Alert dialog">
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

      <p role="status">{message}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };
