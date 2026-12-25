# Media health

Future feature. Check each file Crabber acquires once after completion, then only when it changes or is replaced. Run in the background without delaying Jellyfin discovery or Watch. Skip periodic library scans and unmanaged files. Use one built-in verification policy without user-facing levels.

Docker includes both tools. On native installations, check for `ffmpeg` and `ffprobe` on PATH when enabling verification. If either is missing, leave verification disabled, explain how to add the tools to PATH and link to [FFmpeg installation options](https://ffmpeg.org/download.html). Other Crabber features remain available.

Use FFprobe to inspect streams, dimensions, duration and audio tracks. FFmpeg can check whether video decodes. Distinguish an observed mismatch, such as a 720p stream advertised as 1080p, from a suspected upscale, such as 720p content encoded at 1080p. A re-encode alone does not establish a quality problem.

Show a check for verified media or a warning with the reason for concern. Leave the visual design to the UI phase. Suspected upscaling or compression artifacts warrant a warning only.

## Replacement

Automatically seek a replacement for confirmed corruption, unreadable media or the wrong content. Evaluate verified resolution mismatches against the [chosen quality policy](release-selection.md#request-controls). An accepted lower-quality release is healthy if it matches what was selected.

Allow two replacement attempts after the original acquisition, three releases in total. Keep the attempt count across replacements. Stop if the selection is removed. If no good replacement is found, keep the best playable copy still available, show a warning and allow a manual retry. Respect [whole-download removal boundaries](file-storage.md#removal-by-download).
