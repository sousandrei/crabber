import type { Meta, StoryObj } from "@storybook/react";
import { Download, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "./Button";
import styles from "./Button.stories.module.css";

const meta = { title: "Controls/Button", component: Button } satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

function Sample({ name, letter }: { name: string; letter: string }) {
  const [pending, setPending] = useState(false);
  return (
    <section className={styles.row} data-option={letter}>
      <h2>
        <span>{letter}</span>
        {name}
      </h2>
      <div className={styles.actions}>
        <Button
          pending={pending}
          onClick={() => {
            setPending(true);
            setTimeout(() => setPending(false), 1400);
          }}
        >
          <Download aria-hidden />
          Download
        </Button>
        <Button variant="secondary">
          <Play aria-hidden />
          Watch
        </Button>
        <Button variant="danger">
          <Trash2 aria-hidden />
          Delete
        </Button>
      </div>
    </section>
  );
}

export const Compare: Story = {
  render: () => (
    <main className={styles.board}>
      <header>
        <img src="./crabber.svg" alt="" width="44" height="44" />
        Crabber
      </header>
      <h1>Buttons</h1>
      <Sample letter="A" name="Soft corners" />
      <Sample letter="B" name="Pill" />
      <Sample letter="C" name="High contrast" />
      <p>Click Download to preview the pending state. No media will change.</p>
    </main>
  ),
};

export const Playground: Story = {
  args: { variant: "primary", children: "Download", pending: false, disabled: false },
  argTypes: { variant: { control: "inline-radio", options: ["primary", "secondary", "danger"] } },
  decorators: [
    (Story) => (
      <div style={{ padding: 32 }}>
        <Story />
      </div>
    ),
  ],
};
