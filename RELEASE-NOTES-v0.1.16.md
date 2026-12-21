# MC630 PLT Studio v0.1.16

## Back Page Transform fixes
- Add eight resize handles: four corners and four edge midpoints. Resize cursor directions follow the image rotation.
- Fix rotated artwork snapping back to its previous size because Width/Height and X/Y controls were clamping image-local values to unrotated page limits.
- Resize continuously up to page boundaries while preserving the opposite anchor, instead of rejecting the whole drag delta or shifting the image after resizing.
- Keep the drag origin through mouse release so the final pointer position is applied.
- Hold Shift to temporarily toggle the ratio lock; hold Alt to resize from the image center. Ctrl-drag continues to duplicate and move artwork.

Validation: 234 automated tests passed; 9 manual/device/performance diagnostics remain ignored. Regression checks cover eight handles at 0/30/90/270 degrees, fixed anchors, centered ratio scaling, boundary clamping, rotated cursor directions and the final release delta. A developer UI test using a snapshot of the open document resized a 270-degree image from 8.268 in to 8.865 in while preserving its 6.836 in height.

Download MC630-PLT-Studio.exe, verify it with SHA256SUMS.txt, and retain THIRD-PARTY-NOTICES.txt. Existing installations can use Studio updates.
