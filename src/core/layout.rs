//! Dock size and position from work area and DPI (plan.md §6.9).
//!
//! All sizes here are logical points unless the name says `physical`.
//! Design numbers come from `ui::theme` through [`Metrics`], so core holds no
//! hard-coded design values.

use super::model::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub button: f32,
    /// Gap between two neighbouring buttons.
    pub gap: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    /// Separator line width.
    pub separator: f32,
    /// Space on each side of a separator.
    pub separator_margin: f32,
}

/// One horizontal element of the dock, left to right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Button,
    Separator,
    /// Fixed-width content such as the clock.
    Fixed(f32),
}

impl Metrics {
    pub fn slot_width(&self, slot: Slot) -> f32 {
        match slot {
            Slot::Button => self.button,
            Slot::Separator => self.separator + 2.0 * self.separator_margin,
            Slot::Fixed(w) => w,
        }
    }

    /// Gap placed between `a` and the following `b` (only between two buttons).
    pub fn gap_between(&self, a: Slot, b: Slot) -> f32 {
        if a == Slot::Button && b == Slot::Button {
            self.gap
        } else {
            0.0
        }
    }

    /// Left x offset of every slot, relative to the dock's left edge.
    pub fn slot_offsets(&self, slots: &[Slot]) -> Vec<f32> {
        let mut x = self.pad_x;
        let mut out = Vec::with_capacity(slots.len());
        for (i, &slot) in slots.iter().enumerate() {
            if i > 0 {
                x += self.gap_between(slots[i - 1], slot);
            }
            out.push(x);
            x += self.slot_width(slot);
        }
        out
    }

    /// Dock size in logical points.
    pub fn dock_size(&self, slots: &[Slot]) -> (f32, f32) {
        let content: f32 = slots.iter().map(|&s| self.slot_width(s)).sum::<f32>()
            + slots
                .windows(2)
                .map(|p| self.gap_between(p[0], p[1]))
                .sum::<f32>();
        (content + 2.0 * self.pad_x, self.button + 2.0 * self.pad_y)
    }
}

/// Top-left position (logical points) that centres the dock horizontally in
/// `work_area` (physical pixels) and puts it `bottom_margin` above the bottom.
pub fn dock_position(
    work_area: Rect,
    scale: f32,
    size: (f32, f32),
    bottom_margin: f32,
) -> (f32, f32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let (w, h) = size;
    let x_phys = work_area.left as f32 + (work_area.width() as f32 - w * scale) / 2.0;
    let y_phys = work_area.bottom as f32 - (h + bottom_margin) * scale;
    ((x_phys / scale).round(), (y_phys / scale).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Metrics = Metrics {
        button: 46.0,
        gap: 4.0,
        pad_x: 8.0,
        pad_y: 6.0,
        separator: 1.0,
        separator_margin: 8.0,
    };

    #[test]
    fn size_of_buttons_only() {
        let slots = [Slot::Button; 3];
        // 8 + 46*3 + 4*2 + 8
        assert_eq!(M.dock_size(&slots), (162.0, 58.0));
    }

    #[test]
    fn separator_replaces_gap() {
        let slots = [
            Slot::Button,
            Slot::Separator,
            Slot::Button,
            Slot::Separator,
            Slot::Fixed(50.0),
        ];
        // 8 + 46 + 17 + 46 + 17 + 50 + 8
        assert_eq!(M.dock_size(&slots), (192.0, 58.0));
        assert_eq!(M.slot_offsets(&slots), vec![8.0, 54.0, 71.0, 117.0, 134.0]);
    }

    #[test]
    fn empty_dock_is_just_padding() {
        assert_eq!(M.dock_size(&[]), (16.0, 58.0));
    }

    fn work_area_1080p() -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        }
    }

    #[test]
    fn position_at_100_percent() {
        let pos = dock_position(work_area_1080p(), 1.0, (200.0, 58.0), 12.0);
        assert_eq!(pos, (860.0, 962.0));
    }

    #[test]
    fn position_at_125_and_150_percent() {
        // Physical work area stays 1920x1032; logical coordinates shrink.
        let pos = dock_position(work_area_1080p(), 1.25, (200.0, 58.0), 12.0);
        assert_eq!(pos, (668.0, 756.0)); // (1920-250)/2/1.25 = 668, (1032-87.5)/1.25 = 755.6
        let pos = dock_position(work_area_1080p(), 1.5, (200.0, 58.0), 12.0);
        assert_eq!(pos, (540.0, 618.0));
    }

    #[test]
    fn taskbar_on_top_or_left_offsets_work_area() {
        let top = Rect {
            left: 0,
            top: 48,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            dock_position(top, 1.0, (200.0, 58.0), 12.0),
            (860.0, 1010.0)
        );
        let left = Rect {
            left: 60,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            dock_position(left, 1.0, (200.0, 58.0), 12.0),
            (890.0, 1010.0)
        );
    }

    #[test]
    fn zero_scale_falls_back_to_one() {
        assert_eq!(
            dock_position(work_area_1080p(), 0.0, (200.0, 58.0), 12.0),
            (860.0, 962.0)
        );
    }
}
