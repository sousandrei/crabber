import type { StorybookConfig } from "storybook-react-rsbuild";

export default {
  framework: "storybook-react-rsbuild",
  stories: ["../src/**/*.stories.tsx"],
  staticDirs: ["../public"],
  addons: ["@storybook/addon-a11y"],
} satisfies StorybookConfig;
