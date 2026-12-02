impl A4Studio {
    fn has_shape_repeat_selection(&self) -> bool {
        self.selected_design
            .is_some_and(|i| i < self.layout.design_shapes.len())
            || self
                .selected_cut_shape
                .is_some_and(|i| i < self.layout.manual_cut_paths.len())
            || self.shape_selection.iter().any(|t| match t {
                crate::shape_ops::Target::Design(i) => *i < self.layout.design_shapes.len(),
                crate::shape_ops::Target::Cut(i) => *i < self.layout.manual_cut_paths.len(),
            })
    }
    fn shape_repeat_targets(&self) -> Vec<crate::shape_ops::Target> {
        use crate::shape_ops::Target;
        let mut targets = self.shape_selection.clone();
        if let Some(active) = self
            .selected_design
            .map(Target::Design)
            .or_else(|| self.selected_cut_shape.map(Target::Cut))
            && !targets.contains(&active)
        {
            targets = vec![active];
        }
        targets
    }
    fn sync_shape_repeat(&mut self) -> Result<(), String> {
        if !self.selection.is_empty() {
            return Err("Select Design / Cutline objects without images to repeat them.".into());
        }
        let targets = self.shape_repeat_targets();
        if self
            .shape_repeat
            .as_ref()
            .is_none_or(|repeat| !repeat.matches(&self.layout, &targets))
        {
            self.shape_repeat = Some(crate::shape_repeat::Repeat::new(&self.layout, targets)?);
        }
        Ok(())
    }
    fn apply_shape_copies(&mut self, count: usize, gaps: Option<[f64; 2]>) {
        if self.cut_draft.is_some()
            || self.shape_group_drag.is_some()
            || self.design_drag.is_some()
            || self.cut_shape_drag.is_some()
        {
            return;
        }
        if let Err(error) = self.sync_shape_repeat() {
            self.status = error;
            return;
        }
        let before = ObjectEdit::RepeatedShapes(
            self.layout.column_gap,
            self.layout.row_gap,
            self.layout.design_shapes.clone(),
            self.layout.manual_cut_paths.clone(),
        );
        let old_gaps = [self.layout.column_gap, self.layout.row_gap];
        if let Some([column, row]) = gaps {
            self.layout.column_gap = column;
            self.layout.row_gap = row;
        }
        let mut repeat = self.shape_repeat.take().unwrap();
        let inset = self.edit_inset();
        match repeat.apply(&mut self.layout, count, inset) {
            Ok(()) => {
                if let ObjectEdit::RepeatedShapes(column, row, designs, cuts) = &before
                    && (*column != self.layout.column_gap
                        || *row != self.layout.row_gap
                        || *designs != self.layout.design_shapes
                        || *cuts != self.layout.manual_cut_paths)
                {
                    self.record_layer_edit(before);
                }
                self.preview_cache = None;
                self.back_paths_cache = None;
                self.design_preview = Default::default();
                self.status =
                    format!("Arranged {count} copies of the selected Design / Cutline set.");
            }
            Err(error) => {
                self.layout.column_gap = old_gaps[0];
                self.layout.row_gap = old_gaps[1];
                self.status = error;
            }
        }
        self.shape_repeat = Some(repeat);
    }
    fn fill_shape_sheet(&mut self) {
        match self.sync_shape_repeat().and_then(|_| {
            self.shape_repeat
                .as_ref()
                .unwrap()
                .capacity(&self.layout, self.edit_inset())
        }) {
            Ok(capacity) if capacity > 0 => self.apply_shape_copies(capacity, None),
            Ok(_) => self.status = "Selected objects do not fit within the page margins.".into(),
            Err(error) => self.status = error,
        }
    }
    fn shape_repeat_controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.);
        ui.small("Design / Cutline copies · selected objects form one set");
        if let Err(error) = self.sync_shape_repeat() {
            ui.weak(error);
            return;
        }
        let repeat = self.shape_repeat.as_ref().unwrap();
        let mut count = repeat.count;
        let capacity = repeat
            .capacity(&self.layout, self.edit_inset())
            .unwrap_or(0);
        let mut gaps = [self.layout.column_gap, self.layout.row_gap];
        let mut changed = false;
        let mut fill = false;
        egui::Grid::new("shape-repeat-controls")
            .num_columns(2)
            .min_col_width(90.)
            .spacing([16., 8.])
            .show(ui, |ui| {
                ui.label("Copies");
                ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.x=94.;
                    changed = ui
                        .add_enabled(
                            capacity > 0,
                            egui::DragValue::new(&mut count)
                                .range(1..=capacity.max(1))
                                .update_while_editing(false),
                        )
                        .changed();
                    fill = ui
                        .add_enabled_ui(capacity > 0, |ui| {
                            icon_button(
                                ui,
                                Icon::Duplicate,
                                &format!("Fill sheet ({capacity} copies)"),
                            )
                        })
                        .inner;
                });
                ui.end_row();
                for (axis, label) in [(0, "Column spacing"), (1, "Row spacing")] {
                    ui.label(label);
                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = 80.;
                        ui.spacing_mut().interact_size = egui::vec2(60., 20.);
                        ui.add(crate::ui_theme::small_slider(
                            self.unit
                                .slider(&mut gaps[axis], 0. ..=100.)
                                .fixed_decimals(3),
                        ));
                    });
                    ui.end_row();
                }
            });
        if fill {
            self.fill_shape_sheet();
        } else if changed || gaps != [self.layout.column_gap, self.layout.row_gap] {
            self.apply_shape_copies(count, Some(gaps));
        }
        if capacity == 0 {
            ui.weak("Selected objects do not fit within the page margins.");
        }
        ui.separator();
        self.edit_margin_fields(ui);
    }
}

#[cfg(test)]
mod shape_repeat_integration_tests {
    use super::*;
    fn app() -> A4Studio {
        let mut app = A4Studio::fresh_tab();
        app.drawing_mode = 2;
        app.commit_manual_cut(vec![[20., 20.], [35., 20.], [35., 35.], [20., 20.]]);
        app.selected_design = Some(0);
        app.shape_selection = vec![crate::shape_ops::Target::Design(0)];
        app.undo.clear();
        app
    }
    #[test]
    fn shape_copies_and_spacing_support_single_step_undo_redo() {
        let ctx = egui::Context::default();
        let mut app = app();
        let before = app.layout.clone();
        app.apply_shape_copies(4, Some([5., 7.]));
        assert_eq!(app.layout.design_shapes.len(), 4);
        assert_eq!(app.undo.len(), 1);
        let copied = app.layout.clone();
        app.undo_object(&ctx);
        assert!(app.layout == before);
        app.redo_object(&ctx);
        assert!(app.layout == copied);
        app.apply_shape_copies(2, None);
        assert_eq!(app.layout.design_shapes.len(), 2);
    }
    #[test]
    fn fill_shape_sheet_and_project_roundtrip_preserve_print_and_cut_objects() {
        let ctx = egui::Context::default();
        let mut app = app();
        let image_count = app.layout.count;
        app.fill_shape_sheet();
        let count = app.layout.design_shapes.len();
        assert!(count > 1);
        assert_eq!(app.layout.count, image_count);
        assert!(app.layout.design_shapes.iter().all(|s| s.print && s.cut));
        let project = app.project_snapshot();
        let json = serde_json::to_vec(&project).unwrap();
        let restored: crate::project::Project = serde_json::from_slice(&json).unwrap();
        let source = restored.source().unwrap();
        let mut opened = A4Studio::fresh_tab();
        opened.install_project(restored, source, &ctx);
        assert_eq!(opened.layout.design_shapes.len(), count);
        assert!(opened.cut_file_data().unwrap().contains("PD"));
        assert!(opened.layout.print_design_raster().is_ok());
    }
    #[test]
    fn unrelated_shape_edits_are_not_removed_by_a_stale_repeat_session() {
        let mut app = app();
        app.apply_shape_copies(3, None);
        app.layout.design_shapes[2].fill = Some([255, 0, 0, 255]);
        app.apply_shape_copies(2, None);
        assert_eq!(app.layout.design_shapes.len(), 4);
        assert_eq!(app.layout.design_shapes[2].fill, Some([255, 0, 0, 255]));
    }
}
