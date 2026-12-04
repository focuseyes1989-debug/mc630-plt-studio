# MC630 PLT Studio v0.1.15

## Myanmar filenames and UI labels
- Fix missing Myanmar glyphs with the installed Windows Myanmar Text font fallback.
- Use Windows complex-script text rendering for Myanmar display labels so consonant clusters, medials, vowel signs and marks appear in their proper positions.
- Apply shaped text to project tabs, Recent cards/list/menu and path tooltips, project progress, recovery/unsaved labels and the document status bar, including mixed Latin/Myanmar paths.
- Cache supersampled, DPI-aware labels with bounded memory and preserve tab selection, dragging and closing behavior. Project filenames and stored paths remain unchanged.

## Notes
- This update covers display labels. Text editing controls retain their existing egui editing implementation.
- Windows uses its installed Myanmar Text font; no system fonts are bundled with the application.

Validation: 231 automated tests passed; 9 manual/device/performance diagnostics remain ignored. Local developer UI checks covered Myanmar project tabs, Recent menu entries and the status bar.

Download MC630-PLT-Studio.exe, verify it with SHA256SUMS.txt, and retain THIRD-PARTY-NOTICES.txt. Existing installations can use Studio updates.
