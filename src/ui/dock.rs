//! Draws the capsule and its buttons (plan.md §6.11).

use eframe::egui::{Color32, CornerRadius, Rect, Sense, Ui, pos2, vec2};

use super::icons::IconCache;
use super::{button, clock, theme};
use crate::core::command::Click;
use crate::core::layout::Slot;
use crate::core::model::DockItem;

/// One horizontal element of the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Item(usize),
    Separator,
    Clock,
}

/// Pinned apps, a separator, running unpinned apps, then a separator and the clock.
/// Separators only appear between two non-empty groups.
pub fn elements(items: &[DockItem], show_clock: bool) -> Vec<Element> {
    let mut out = Vec::new();
    let mut prev_pinned = None;
    for (i, item) in items.iter().enumerate() {
        if prev_pinned == Some(true) && !item.pinned {
            out.push(Element::Separator);
        }
        prev_pinned = Some(item.pinned);
        out.push(Element::Item(i));
    }
    if show_clock {
        if !out.is_empty() {
            out.push(Element::Separator);
        }
        out.push(Element::Clock);
    }
    out
}

pub fn slots(elements: &[Element], clock_width: f32) -> Vec<Slot> {
    elements
        .iter()
        .map(|e| match e {
            Element::Item(_) => Slot::Button,
            Element::Separator => Slot::Separator,
            Element::Clock => Slot::Fixed(clock_width),
        })
        .collect()
}

/// What the user did on the dock this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DockAction {
    Clicked(usize, Click),
    /// Right-click: open the context menu above this button rect.
    Menu(usize, Rect),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DockOutput {
    pub action: Option<DockAction>,
    /// Hovered button index and its rect (window-local points).
    pub hovered: Option<(usize, Rect)>,
    /// Rect of every button, by item index (window-local points).
    pub rects: Vec<(usize, Rect)>,
    /// A pinned button being dragged: its index and the pointer x (window-local).
    pub dragging: Option<(usize, f32)>,
    /// A drag ended this frame (time to save the new order).
    pub drag_stopped: bool,
}

/// Draws the dock at the top-left of `ui`.
pub fn show(
    ui: &mut Ui,
    items: &[DockItem],
    icons: &IconCache,
    elements: &[Element],
    clock_width: f32,
    clock_text: &str,
    accent: Color32,
) -> DockOutput {
    let m = theme::METRICS;
    let slots = slots(elements, clock_width);
    let (w, h) = m.dock_size(&slots);
    let origin = ui.max_rect().min;
    let dock_rect = Rect::from_min_size(origin, vec2(w, h));

    ui.painter().rect_filled(
        dock_rect,
        CornerRadius::same((h / 2.0) as u8),
        theme::DOCK_BG,
    );

    let mut out = DockOutput::default();
    for ((element, slot), x) in elements.iter().zip(&slots).zip(m.slot_offsets(&slots)) {
        let rect = Rect::from_min_size(
            pos2(origin.x + x, origin.y + m.pad_y),
            vec2(m.slot_width(*slot), m.button),
        );
        match *element {
            Element::Item(i) => {
                let item = &items[i];
                let id = ui.scope_id().with(("dock-item", &item.key));
                // Only pinned buttons can be dragged to reorder.
                let sense = if item.pinned {
                    Sense::click_and_drag()
                } else {
                    Sense::click()
                };
                let response = ui.interact(rect, id, sense);
                out.rects.push((i, rect));
                if response.dragged()
                    && let Some(p) = response.interact_pointer_pos()
                {
                    out.dragging = Some((i, p.x));
                }
                if response.drag_stopped() {
                    out.drag_stopped = true;
                }
                button::paint(ui, rect, &response, item, icons.get(&item.key), accent, id);
                if response.hovered() {
                    out.hovered = Some((i, rect));
                }
                if response.clicked() {
                    out.action = Some(DockAction::Clicked(i, Click::Primary));
                } else if response.middle_clicked() {
                    out.action = Some(DockAction::Clicked(i, Click::Middle));
                } else if response.secondary_clicked() {
                    out.action = Some(DockAction::Menu(i, rect));
                }
            }
            Element::Separator => button::paint_separator(ui, rect),
            Element::Clock => clock::paint(ui, rect, clock_text),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{AppKey, WindowId};

    fn item(pinned: bool) -> DockItem {
        DockItem {
            key: AppKey::Unknown(WindowId(0)),
            name: String::new(),
            pinned,
            windows: Vec::new(),
            is_active: false,
        }
    }

    #[test]
    fn separator_between_pinned_and_running() {
        let items = [item(true), item(true), item(false)];
        assert_eq!(
            elements(&items, true),
            vec![
                Element::Item(0),
                Element::Item(1),
                Element::Separator,
                Element::Item(2),
                Element::Separator,
                Element::Clock
            ]
        );
    }

    #[test]
    fn no_separator_with_a_single_group() {
        let items = [item(false), item(false)];
        assert_eq!(
            elements(&items, false),
            vec![Element::Item(0), Element::Item(1)]
        );
    }

    #[test]
    fn clock_alone_has_no_separator() {
        assert_eq!(elements(&[], true), vec![Element::Clock]);
    }
}
