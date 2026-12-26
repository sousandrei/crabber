# Frontend architecture

Decision 34 places the React application in a single package under `web/`. Use strict TypeScript, Bun for dependency management and scripts, and Rsbuild for development and production builds. Keep the frontend and its design system in the same package.

## Project layout

| Path | Responsibility |
| --- | --- |
| `web/src/api/` | Generated Connect RPC clients and shared transport configuration |
| `web/src/routes/` | TanStack Router routes and navigation |
| `web/src/features/` | Crabber workflows, queries and media-specific components |
| `web/src/components/` | Reusable controls built with Base UI and Lucide icons |
| `web/src/styles/` | Shared design tokens expressed as CSS custom properties |
| `web/.storybook/` | Storybook configuration for component review |

Keep the Bun lockfile, package manifest and frontend tooling configuration in `web/`. No JavaScript workspace is needed.

## Data and validation

Generate TypeScript clients from the same [Protobuf services](../../proto/crabber/v1/) as the Rust backend. Follow the [Buf generation rules](../features/http-server.md#code-generation) and keep generated code out of Git. Proxy API requests from the Rsbuild development server to Axum. In [distributed builds](distribution.md), Axum serves the embedded UI and API from the same origin.

Use TanStack Query for server data and React's built-in state for local interactions. For example, a title's shared selection comes from the server. An unsubmitted language choice belongs to the form.

Start with Base UI Form and Field. Use Zod for input validation and data that needs runtime checks. Rely on generated types for the RPC contract. The server still [validates integrations before saving](../features/setup.md#validate-before-saving).

## Design system and review

Follow the [design and user experience decisions](design.md). Build Crabber's own controls on Base UI. Keep each component's CSS Module beside it and use shared tokens for common values. Keep media rules in features so a reusable dialog can handle focus and dismissal while the deletion flow determines which episodes the user must confirm.

Use Storybook to review components in isolation before assembling screens. Show the states each feature needs, including loading, errors and disabled actions where applicable. The user decides the visual direction using these previews. Verify Storybook runs with Bun and Rsbuild during initial setup.

Use Biome for formatting and linting and Rstest for tests.

## Development skills

The selected Codex skills are installed globally and are independent of the application build.

| Work | Skills |
| --- | --- |
| Design and interface review | Impeccable, Vercel Web Design Guidelines |
| React performance and component composition | Vercel React Best Practices, Vercel Composition Patterns |
| Browser capabilities and compatibility | Google Modern Web Guidance |
| Testing | Rstest Best Practices |
