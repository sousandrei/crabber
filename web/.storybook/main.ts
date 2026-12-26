import type { StorybookConfig } from "storybook-react-rsbuild";

export default {
  storySorts: [
    {
      order: [
        "Design System",
        "Components",
        ["Actions", "Inputs", "Navigation", "Feedback", "Overlays", "Layout", "Media"],
        "Patterns",
      ],
      method: "alphabetical",
    },
  ],
  framework: "storybook-react-rsbuild",
  stories: ["../src/**/*.stories.tsx"],
  staticDirs: ["../public"],
  addons: ["@storybook/addon-a11y"],
} satisfies StorybookConfig;
