use crate::shape_ops::Target;
use mc630_plt_studio::sheet::{DesignShape, Layout};

pub struct Repeat {
    pub targets: Vec<Target>,
    designs: Vec<DesignShape>,
    cuts: Vec<Vec<[f64; 2]>>,
    after_designs: Vec<DesignShape>,
    after_cuts: Vec<Vec<[f64; 2]>>,
    pub count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layout() -> Layout {
        Layout {
            page_width: 100.,
            page_height: 100.,
            page_margins: Some([10.; 4]),
            column_gap: 5.,
            row_gap: 5.,
            design_shapes: vec![DesignShape {
                path: vec![[20., 20.], [30., 20.], [30., 30.], [20., 20.]],
                fill: Some([20, 40, 60, 255]),
                stroke: [0, 0, 0, 255],
                stroke_width: 0.,
                print: true,
                cut: true,
            }],
            manual_cut_paths: vec![vec![[40., 20.], [50., 20.]]],
            ..Default::default()
        }
    }
    #[test]
    fn shape_repeat_preserves_mixed_set_geometry_styles_and_unrelated_images() {
        let mut layout = layout();
        let original = layout.clone();
        let mut repeat = Repeat::new(
            &layout,
            vec![Target::Design(0), Target::Cut(0), Target::Cut(0)],
        )
        .unwrap();
        assert_eq!(repeat.capacity(&layout, 0.).unwrap(), 10);
        repeat.apply(&mut layout, 4, 0.).unwrap();
        assert_eq!(layout.design_shapes.len(), 4);
        assert_eq!(layout.manual_cut_paths.len(), 4);
        for (i, shape) in layout.design_shapes.iter().enumerate() {
            assert_eq!(shape.fill, original.design_shapes[0].fill);
            assert!(shape.print && shape.cut);
            assert_eq!(layout.manual_cut_paths[i][0][0] - shape.path[0][0], 20.);
            assert_eq!(layout.manual_cut_paths[i][0][1], shape.path[0][1]);
        }
        assert_eq!(layout.design_shapes[0].path[0], [10., 10.]);
        assert_eq!(layout.design_shapes[1].path[0], [45., 10.]);
        assert_eq!(layout.design_shapes[2].path[0], [10., 25.]);
        assert_eq!(layout.count, original.count);
        assert_eq!(layout.custom, original.custom);
        assert_eq!(layout.use_manual_cut_paths, original.use_manual_cut_paths);
    }
    #[test]
    fn shape_repeat_count_changes_replace_generated_copies() {
        let mut layout = layout();
        let targets = vec![Target::Design(0)];
        let mut repeat = Repeat::new(&layout, targets.clone()).unwrap();
        repeat.apply(&mut layout, 8, 0.).unwrap();
        repeat.apply(&mut layout, 3, 0.).unwrap();
        assert_eq!(layout.design_shapes.len(), 3);
        assert_eq!(layout.manual_cut_paths.len(), 1);
        assert!(repeat.matches(&layout, &targets));
        layout.design_shapes[2].path[0][0] += 1.;
        assert!(!repeat.matches(&layout, &targets));
    }
    #[test]
    fn shape_repeat_obeys_stroke_padding_margins_and_ccd_inset() {
        let mut layout = layout();
        layout.page_margins = Some([4., 7., 5., 9.]);
        layout.design_shapes[0].stroke_width = 2.;
        let mut repeat = Repeat::new(&layout, vec![Target::Design(0)]).unwrap();
        let count = repeat.capacity(&layout, 12.).unwrap();
        repeat.apply(&mut layout, count, 12.).unwrap();
        for shape in &layout.design_shapes {
            for [x, y] in &shape.path {
                assert!(*x >= 13. && *x <= 87.);
                assert!(*y >= 13. && *y <= 87.);
            }
        }
    }
    #[test]
    fn shape_repeat_rejects_overflow_atomically_and_caps_manual_point_count() {
        let mut layout = layout();
        let before = layout.clone();
        let mut repeat = Repeat::new(&layout, vec![Target::Design(0)]).unwrap();
        assert!(repeat.apply(&mut layout, 1000, 0.).is_err());
        assert!(layout == before);
        layout.manual_cut_paths = vec![
            (0..3000)
                .map(|i| [20. + (i % 2) as f64, 20. + (i % 3) as f64])
                .collect(),
        ];
        let repeat = Repeat::new(&layout, vec![Target::Cut(0)]).unwrap();
        assert_eq!(repeat.capacity(&layout, 0.).unwrap(), 3);
    }
}
impl Repeat {
    pub fn new(layout: &Layout, mut targets: Vec<Target>) -> Result<Self, String> {
        targets.sort_by_key(|t| match t {
            Target::Design(i) => (0, *i),
            Target::Cut(i) => (1, *i),
        });
        targets.dedup();
        if targets.is_empty()
            || targets.iter().any(|t| match t {
                Target::Design(i) => *i >= layout.design_shapes.len(),
                Target::Cut(i) => *i >= layout.manual_cut_paths.len(),
            })
        {
            return Err("Select Design or Cutline objects first.".into());
        }
        Ok(Self {
            targets,
            designs: layout.design_shapes.clone(),
            cuts: layout.manual_cut_paths.clone(),
            after_designs: layout.design_shapes.clone(),
            after_cuts: layout.manual_cut_paths.clone(),
            count: 1,
        })
    }
    pub fn matches(&self, layout: &Layout, targets: &[Target]) -> bool {
        let mut selected = targets.to_vec();
        selected.sort_by_key(|t| match t {
            Target::Design(i) => (0, *i),
            Target::Cut(i) => (1, *i),
        });
        selected.dedup();
        self.targets == selected
            && self.after_designs == layout.design_shapes
            && self.after_cuts == layout.manual_cut_paths
    }
    fn path(&self, t: &Target) -> &[[f64; 2]] {
        match t {
            Target::Design(i) => &self.designs[*i].path,
            Target::Cut(i) => &self.cuts[*i],
        }
    }
    fn grid(
        &self,
        layout: &Layout,
        inset: f64,
    ) -> Result<([f64; 2], [f64; 2], [f64; 2], usize, usize), String> {
        let points: Vec<_> = self
            .targets
            .iter()
            .flat_map(|t| self.path(t).iter().copied())
            .collect();
        if points.is_empty() || points.iter().flatten().any(|p| !p.is_finite()) {
            return Err("Selected objects have invalid geometry.".into());
        }
        let [x0, y0, x1, y1] = crate::cut_tools::bounds(&points);
        let pad = self
            .targets
            .iter()
            .map(|t| match t {
                Target::Design(i) => self.designs[*i].stroke_width / 2.,
                Target::Cut(_) => layout.contour_offset.max(0.),
            })
            .fold(0., f64::max);
        let size = [
            (x1 - x0 + 2. * pad).max(0.01),
            (y1 - y0 + 2. * pad).max(0.01),
        ];
        let [left, right, top, bottom] = layout.margins();
        let origin = [left.max(inset), top.max(inset)];
        let available = [
            layout.page_width - right.max(inset) - origin[0],
            layout.page_height - bottom.max(inset) - origin[1],
        ];
        let gaps = [layout.column_gap, layout.row_gap];
        if gaps.iter().any(|v| !v.is_finite() || *v < 0.) || size.iter().any(|v| !v.is_finite()) {
            return Err("Invalid object size or spacing.".into());
        }
        let dims = |axis: usize| -> usize {
            if available[axis] + 1e-8 < size[axis] {
                0
            } else {
                ((available[axis] + gaps[axis] + 1e-8) / (size[axis] + gaps[axis]))
                    .floor()
                    .clamp(0., 1000.) as usize
            }
        };
        Ok((
            [x0 - pad, y0 - pad],
            origin,
            [size[0] + gaps[0], size[1] + gaps[1]],
            dims(0),
            dims(1),
        ))
    }
    pub fn capacity(&self, layout: &Layout, inset: f64) -> Result<usize, String> {
        let (_, _, _, cols, rows) = self.grid(layout, inset)?;
        let nd = self
            .targets
            .iter()
            .filter(|t| matches!(t, Target::Design(_)))
            .count();
        let nc = self.targets.len() - nd;
        let dp = self
            .targets
            .iter()
            .filter(|t| matches!(t, Target::Design(_)))
            .map(|t| self.path(t).len())
            .sum::<usize>();
        let cp = self
            .targets
            .iter()
            .filter(|t| matches!(t, Target::Cut(_)))
            .map(|t| self.path(t).len())
            .sum::<usize>();
        let cut_objects = self.designs.iter().filter(|s| s.cut).count() + self.cuts.len();
        let selected_cut = self
            .targets
            .iter()
            .filter(|t| match t {
                Target::Design(i) => self.designs[*i].cut,
                Target::Cut(_) => true,
            })
            .count();
        let dpoints = self.designs.iter().map(|s| s.path.len()).sum::<usize>();
        let cpoints = self.cuts.iter().map(Vec::len).sum::<usize>();
        Ok((1..=cols.saturating_mul(rows).min(1000))
            .take_while(|n| {
                let extra = n - 1;
                self.designs.len() + extra * nd <= 100
                    && self.cuts.len() + extra * nc <= 100
                    && cut_objects + extra * selected_cut <= 100
                    && dpoints + extra * dp <= 100_000
                    && cpoints + extra * cp <= 10_000
            })
            .last()
            .unwrap_or(0))
    }
    pub fn apply(&mut self, layout: &mut Layout, count: usize, inset: f64) -> Result<(), String> {
        let capacity = self.capacity(layout, inset)?;
        if count == 0 || count > capacity {
            return Err(format!(
                "Only {capacity} copies fit within the page margins and object limits."
            ));
        }
        let (base, origin, pitch, cols, _) = self.grid(layout, inset)?;
        let mut next = layout.clone();
        next.design_shapes = self.designs.clone();
        next.manual_cut_paths = self.cuts.clone();
        for copy in 0..count {
            let delta = [
                origin[0] + (copy % cols) as f64 * pitch[0] - base[0],
                origin[1] + (copy / cols) as f64 * pitch[1] - base[1],
            ];
            for target in &self.targets {
                let path = self
                    .path(target)
                    .iter()
                    .map(|p| [p[0] + delta[0], p[1] + delta[1]])
                    .collect();
                match target {
                    Target::Design(i) => {
                        let mut shape = self.designs[*i].clone();
                        shape.path = path;
                        if copy == 0 {
                            next.design_shapes[*i] = shape;
                        } else {
                            next.design_shapes.push(shape);
                        }
                    }
                    Target::Cut(i) => {
                        if copy == 0 {
                            next.manual_cut_paths[*i] = path;
                        } else {
                            next.manual_cut_paths.push(path);
                        }
                    }
                }
            }
        }
        next.validate_manual_cut_paths()?;
        self.count = count;
        self.after_designs = next.design_shapes.clone();
        self.after_cuts = next.manual_cut_paths.clone();
        layout.design_shapes = next.design_shapes;
        layout.manual_cut_paths = next.manual_cut_paths;
        Ok(())
    }
}
