import type { Meta, StoryObj } from "@storybook/react";
import { Board } from "../../../.storybook/Board";
import { Button } from "../Button/Button";
import { ToastProvider, useToast } from "./Toast";
import styles from "./Toast.stories.module.css";

export default { title: "Components/Feedback/Toast", component: ToastProvider } satisfies Meta<
  typeof ToastProvider
>;

function Examples() {
  const notify = useToast();
  return (
    <Board title="Toast">
      <div className={styles.actions}>
        <Button
          variant="secondary"
          onClick={() =>
            notify({
              id: "queue",
              tone: "info",
              title: "Waiting for a release",
              description: "Dune will download when 4K is available.",
            })
          }
        >
          Info
        </Button>
        <Button
          variant="secondary"
          onClick={() =>
            notify({
              id: "cleanup",
              tone: "success",
              title: "12.4 GB freed",
              description: "Removed 3 watched episodes.",
            })
          }
        >
          Success
        </Button>
        <Button
          variant="secondary"
          onClick={() =>
            notify({
              id: "space",
              tone: "warning",
              title: "Download on hold",
              description: "Free 15 GB to download The Bear.",
            })
          }
        >
          Warning
        </Button>
        <Button
          variant="secondary"
          onClick={() =>
            notify({
              id: "retry",
              tone: "error",
              title: "Couldn’t refresh activity",
              description: "Showing the last known download progress.",
              action: {
                label: "Retry",
                onClick: () => notify({ tone: "success", title: "Activity refreshed" }),
              },
            })
          }
        >
          Error with retry
        </Button>
      </div>
      <p>These examples use sample data. Retry simulates a successful refresh.</p>
    </Board>
  );
}

export const Overview: StoryObj = {
  render: () => (
    <ToastProvider>
      <Examples />
    </ToastProvider>
  ),
};
