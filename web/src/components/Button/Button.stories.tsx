import type { Meta, StoryObj } from "@storybook/react";
import { Download, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "./Button";
import styles from "./Button.stories.module.css";

const meta = { title: "Controls/Button", component: Button } satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

function Sample({ disabled = false }: { disabled?: boolean }) {
  const [pending, setPending] = useState(false);
  return (
    <section className={styles.row}>
      <h2>{disabled ? "Disabled" : "Actions"}</h2>
      <div className={styles.actions}>
        <Button
          disabled={disabled}
          pending={pending}
          onClick={() => {
            setPending(true);
            setTimeout(() => setPending(false), 1400);
          }}
        >
          <Download aria-hidden />
          Download
        </Button>
        <Button disabled={disabled} variant="success">
          <Play aria-hidden fill="currentColor" />
          Watch
        </Button>
        <Button disabled={disabled} variant="danger">
          <Trash2 aria-hidden />
          Delete
        </Button>
      </div>
    </section>
  );
}

export const Overview: Story = {
  render: () => (
    <main className={styles.board}>
      <header>
        <img src="./crabber.svg" alt="" width="44" height="44" />
        Crabber
      </header>
      <h1>Buttons</h1>
      <Sample />
      <section className={styles.row}>
        <h2>Secondary</h2>
        <div className={styles.secondary}>
          <Button variant="secondary">Cancel</Button>
          <Button variant="secondary">View details</Button>
        </div>
      </section>
      <Sample disabled />
      <p>Click Download to preview the pending state. No media will change.</p>
    </main>
  ),
};

export const Playground: Story = {
  args: {
    variant: "primary",
    children: "Download",
    pending: false,
    disabled: false,
  },
  argTypes: {
    variant: { control: "inline-radio", options: ["primary", "secondary", "success", "danger"] },
  },
  decorators: [
    (Story) => (
      <div style={{ padding: 32 }}>
        <Story />
      </div>
    ),
  ],
};
