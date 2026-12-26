import type { Meta, StoryObj } from "@storybook/react";
import { Download, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Button } from "./Button";
import styles from "./Button.stories.module.css";

const meta = { title: "Components/Actions/Button", component: Button } satisfies Meta<
  typeof Button
>;
export default meta;
type Story = StoryObj<typeof meta>;

function Sample({ disabled = false }: { disabled?: boolean }) {
  const [pending, setPending] = useState(false);
  return (
    <Row title={disabled ? "Disabled" : "Actions"}>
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
    </Row>
  );
}

export const Overview: Story = {
  render: () => (
    <Board title="Buttons">
      <Sample />
      <Row title="Secondary">
        <div className={styles.secondary}>
          <Button variant="secondary">View details</Button>
        </div>
      </Row>
      <Row title="Ghost">
        <Button variant="ghost">Cancel</Button>
      </Row>
      <Sample disabled />
      <p>Click Download to preview the pending state. No media will change.</p>
    </Board>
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
    variant: {
      control: "inline-radio",
      options: ["primary", "secondary", "ghost", "success", "danger"],
    },
  },
  decorators: [
    (Story) => (
      <div style={{ padding: 32 }}>
        <Story />
      </div>
    ),
  ],
};
