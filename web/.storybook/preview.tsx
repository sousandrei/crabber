import type { Preview } from "@storybook/react";
import "../src/styles/theme.css";

export default {
  globalTypes: {
    theme: {
      toolbar: { icon: "contrast", items: ["system", "light", "dark"], dynamicTitle: true },
    },
  },
  initialGlobals: { theme: "system" },
  parameters: {
    layout: "fullscreen",
    backgrounds: { disable: true },
    a11y: { test: "error" },
  },
  decorators: [
    (Story, context) => (
      <div className="canvas" data-theme={context.globals.theme}>
        <Story />
      </div>
    ),
  ],
} satisfies Preview;
