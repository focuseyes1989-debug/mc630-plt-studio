# MC630 PLT Studio v0.1.17

## Copy/Paste between documents and Studio windows
- Copy Main artwork between separate Studio processes while preserving physical size, rotation, opacity, SVG metadata and linked outlines. Windows clipboard data now contains the source bytes and metadata rather than relying only on an in-process token.
- Copy Back artwork between documents and Studio windows with its size, angle and flips preserved. Keep the standard bitmap format available for other applications.
- Paste onto an occupied sheet by overlapping existing artwork when no free slot is available. Full-page images can use the page edges; pasting does not resize them to fit margins.
- Handle both Paste-on-press and key-release Ctrl+V events without duplicate pastes or requiring Ctrl to remain held through V release.
- Bound private clipboard payload sizes and invalidate cached copies when the Windows clipboard is replaced.

## Page size message
- Clarify that an incompatible page size has not been applied, and ask the user to move or resize the image to fit the requested dimensions. Artwork larger than the destination page still requires adjustment.

## Notes and validation
- Use this version in both Studio instances for the new cross-process metadata transfer.
- 238 automated tests passed; 10 manual/device/performance diagnostics are excluded from the normal suite. The native cross-process clipboard probe was run explicitly and passed.
- Two separate developer Studio windows were tested through Ctrl+C/Ctrl+V and save: Main rotation 90 degrees / opacity 128, plus Back rotation 270 degrees / Flip H / 30 x 40 mm size were retained.

Download MC630-PLT-Studio.exe, verify it with SHA256SUMS.txt, and retain THIRD-PARTY-NOTICES.txt. Existing installations can use Studio updates.
