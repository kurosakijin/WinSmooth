//! Where the cards of the overview and their parts are.

use super::*;

pub(super) struct Layout {
    pub(super) cards: Vec<RECT>,
    pub(super) parts: Vec<(Part, RECT)>,
    pub(super) height: i32,
}

/// Places everything for a column `w` wide (logical px, from its top left corner): two columns of cards, one when narrow.
pub(super) fn layout(w: i32) -> Layout {
    let two = w >= 600;
    let half = if two { (w - GAP) / 2 } else { w };
    let at = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
    let (mut cards, mut parts) = (vec![], vec![]);
    let wide = w >= 790;
    let mid = if two { (w / 2).min(w - 306) } else { 0 };
    let split = mid + (w - mid) / 2;
    let row = if two { 10 } else { 92 };
    let first = if two { 118 } else { 162 };
    cards.push(at(0, 0, w, first - GAP));
    parts.push((Part::Device, at(0, 0, if two { mid } else { w }, if two { 104 } else { 90 })));
    parts.push((Part::Category(3), at(mid, row, split - mid, if two { 84 } else { 60 })));
    parts.push((Part::HomeUpdate, at(split, row, w - split, if two { 84 } else { 60 })));
    let left = if wide { half } else { w };
    cards.push(at(0, first, left, 314));
    for (i, page) in [APPS_PAGE, 0, TOPBAR_PAGE].into_iter().enumerate() {
        parts.push((Part::Recommended(page), at(0, first + 107 + 69 * i as i32, left, 69)));
    }
    let (x, y) = if wide { (w - half, first) } else { (0, first + 314 + GAP) };
    let height = if wide { 314 } else { 222 };
    cards.push(at(x, y, left, height));
    parts.push((Part::StorageSummary, at(x, y + height - 116, left, 58)));
    parts.push((Part::Recommended(ABOUT_PAGE), at(x, y + height - 58, left, 58)));
    Layout { cards, parts, height: y + height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_stay_inside_one_card_and_never_overlap_at_any_width() {
        for w in (330..=900).step_by(10) {
            {
                let l = layout(w);
                for (i, (pt, r)) in l.parts.iter().enumerate() {
                    assert!(r.right > r.left && r.bottom > r.top, "{pt:?} is empty at {w}");
                    assert_eq!(l.cards.iter().filter(|c| r.left >= c.left && r.right <= c.right && r.top >= c.top && r.bottom <= c.bottom).count(), 1, "{pt:?} at {w}");
                    for (other, o) in &l.parts[i + 1..] {
                        assert!(o.left >= r.right || o.right <= r.left || o.top >= r.bottom || o.bottom <= r.top, "{pt:?} over {other:?} at {w}");
                    }
                }
                assert!(l.cards.iter().all(|c| c.left >= 0 && c.right <= w && c.bottom <= l.height));
            }
        }
    }
}
