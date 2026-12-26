# Design and user experience

Decision 35 guides the [web frontend](frontend.md) on phones and desktops. Crabber should feel like a spacious cinema catalog. Let the artwork supply vivid color. Keep navigation, status and actions quiet enough that someone can find a title, download it or open it in Jellyfin without sorting through competing controls.

## Identity and typography

Use a minimal, abstract geometric mark inspired by a crab. Explore coral through orange for the accent, with neutral surfaces in both themes. Make destructive actions distinguishable from ordinary brand accents.

Use **Instrument Sans** for controls, navigation, body text and metadata. Pair it with **Instrument Serif** for selected editorial headings and prominent titles. Keep spacing generous even in settings and activity views. Group related information and reveal secondary controls when needed. Start with soft geometric controls and compare sharper poster corners in Storybook.

Support light, dark and system themes. Follow the system preference by default and remember an explicit override. Review both themes with real artwork. Exact colors, sizes and radii come from visual review.

## Navigation and discovery

Use editorial navigation on desktop. Keep Discover, My Media, search and active downloads easy to reach while scrolling. On phones use a bottom dock for Discover, Search, My Media and Activity. Keep administration in the profile menu. Show a service warning only when something needs attention.

Follow the [four discovery feeds and live search behavior](../features/metadata.md#first-browsing-experience). Give search results and title details dedicated pages. Preserve the query and scroll position when returning from a title. Keep title facts compact and expand seasons and episodes inline. Avoid autoplay and oversized promotional banners.

## Actions and feedback

- Download immediately with the visible defaults. Show quality and language beside the action. Open the [request options](../features/release-selection.md#request-controls) in a popover or mobile sheet.
- Follow the [title's current state](../features/metadata.md#title-details-and-actions) for its primary action. Watch opens Jellyfin. Provide a quick progress preview and a dedicated activity view.
- Before deleting, show the [entire affected download](../features/file-storage.md#removal-by-download). Distinguish deleting files from stopping future episodes.
- Acknowledge actions immediately. Keep cached results visible during refresh, use skeletons for predictable layouts and update progress in place. Keep routine success quiet.
- Explain errors near the affected action and offer recovery where possible. Follow the [status behavior for partial and critical failures](resilience.md#user-feedback).

## Access and language

Target WCAG 2.2 AA from the first components. Support keyboard navigation, visible focus, focus restoration, screen readers and touch without requiring hover. Pair color with text or another cue. Respect reduced motion. Provide search shortcuts without intercepting text entry.

Use Lingui and ship English initially. Use browser locale formatting for dates, durations, file sizes and numbers. Interface translation is independent of the preference for original media titles.

## Review workflow

Compare visual directions using the same titles on desktop and phone. After user review, refine tokens and components in Storybook, then assemble the application and connect it to the backend. Review loading, empty, unavailable and destructive states alongside the happy path.
