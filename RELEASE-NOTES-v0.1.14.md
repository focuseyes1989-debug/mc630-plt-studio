# MC630 PLT Studio v0.1.14

## Copies and Fill Sheet for Design / Cutline objects
- Use Copies and the adjacent Fill Sheet icon for selected Design shapes and standalone Cutline paths in Layout properties. The Layout menu and Settings also support shape repeat selections.
- Repeat several selected objects as one set while preserving their relative positions, path geometry, fill/stroke styles and Print/Cut flags. Copies includes the original set.
- Arrange copies from the usable top-left margin using column and row spacing. Fill Sheet accounts for stroke padding, margins, CCD clearance and existing object/point limits.
- Adjust count and spacing for the same unchanged selected set without repeatedly multiplying its generated copies. Keep unrelated shapes and images intact.
- Support Undo/Redo for array and spacing changes. Generated objects are normal layers retained by project/recovery save/open and Print/Cut output.
- Match the Copies input size to the existing image repeat control.

## Notes
- Repeat editing state belongs to the current page/session. Editing shapes, changing the selection or reopening the project starts a new repeat operation; existing generated objects remain saved.
- Existing shape/point limits can cap Fill Sheet before the entire page is occupied. Design/Cutline repeat requires a shape-only selection; image copies retain their existing controls.
- Circle geometry was measured separately; this release does not change the Circle/Ellipse tool or its polygon approximation.

Validation: 227 automated tests passed; 9 manual/device/performance diagnostics remain ignored. Local UI testing verified Fill Sheet producing 24 Design copies.

Download MC630-PLT-Studio.exe, verify it with SHA256SUMS.txt, and retain THIRD-PARTY-NOTICES.txt. Existing installations can use Studio updates.
