//! Pixel placement of ungrouped desktop tiles, independent of the Windows shell.

/// Screen or occupied rectangle in physical pixels (left, top, width, height).
pub type Rect = (i32, i32, i32, i32);

/// Find the closest top-left point that fits entirely on one screen. Rectangles
/// may touch along a side. Ties prefer a smaller vertical move, then top/left.
pub fn place(
    preferred: (i32, i32),
    size: (i32, i32),
    screens: &[Rect],
    occupied: &[Rect],
) -> Option<(i32, i32)> {
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    if w <= 0 || h <= 0 {
        return None;
    }
    let (px, py) = (i64::from(preferred.0), i64::from(preferred.1));
    // An obstacle forbids these inclusive ranges of tile origins. Widen
    // before arithmetic because virtual desktop coordinates can be negative.
    let mut blocked = Vec::with_capacity(occupied.len());
    for &(x, y, width, height) in occupied {
        if width > 0 && height > 0 {
            let (x, y) = (i64::from(x), i64::from(y));
            blocked.push((
                y - h + 1,
                y + i64::from(height) - 1,
                x - w + 1,
                x + i64::from(width) - 1,
            ));
        }
    }
    // The common case needs no sorting or search.
    if screens.iter().any(|&(x, y, width, height)| {
        px >= i64::from(x)
            && py >= i64::from(y)
            && px + w <= i64::from(x) + i64::from(width)
            && py + h <= i64::from(y) + i64::from(height)
    }) && !blocked
        .iter()
        .any(|&(a, b, l, r)| (a..=b).contains(&py) && (l..=r).contains(&px))
    {
        return Some(preferred);
    }
    blocked.sort_unstable();
    let mut best: Option<(i128, i128, i64, i64)> = None;
    for &(x, y, width, height) in screens {
        let (left, top) = (i64::from(x), i64::from(y));
        let right = (left + i64::from(width) - w).min(i64::from(i32::MAX));
        let bottom = (top + i64::from(height) - h).min(i64::from(i32::MAX));
        if left > right || top > bottom {
            continue;
        }
        // For each feasible row, its closest x is either the preferred x
        // clamped to this screen, or immediately beside a blocked interval.
        // At each such x, merge the blocked y ranges in one linear pass.
        let mut columns = vec![px.clamp(left, right)];
        for &(a, b, l, r) in &blocked {
            if a <= bottom && b >= top {
                columns.extend(
                    [l - 1, r + 1]
                        .into_iter()
                        .filter(|x| (left..=right).contains(x)),
                );
            }
        }
        columns.sort_unstable_by_key(|&x| ((x - px).abs(), x));
        columns.dedup();
        for x in columns {
            let dx = i128::from(x - px);
            if best.is_some_and(|(distance, ..)| dx * dx > distance) {
                break;
            }
            let mut consider = |lo: i64, hi: i64| {
                if lo <= hi {
                    let y = py.clamp(lo, hi);
                    let dy = i128::from(y - py);
                    let score = (dx * dx + dy * dy, dy.abs(), y, x);
                    if best.is_none_or(|old| score < old) {
                        best = Some(score);
                    }
                }
            };
            let mut free_start = top;
            for &(a, b, l, r) in &blocked {
                if a > bottom || free_start > bottom {
                    break;
                }
                if x >= l && x <= r && b >= free_start {
                    consider(free_start, a - 1);
                    free_start = b + 1;
                }
            }
            consider(free_start, bottom);
        }
    }
    best.map(|(_, _, y, x)| (x as i32, y as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manually_moved_recycle_bin_keeps_its_position() {
        let screens = [(0, 0, 1920, 1040)];
        let occupied = [(0, 0, 400, 640), (480, 151, 80, 96)];
        assert_eq!(
            place((400, 151), (80, 96), &screens, &occupied),
            Some((400, 151))
        );
    }

    #[test]
    fn this_pc_avoids_both_a_box_and_a_previously_placed_tile() {
        let screens = [(0, 0, 800, 600)];
        let occupied = [(0, 0, 300, 500), (300, 0, 100, 120)];
        assert_eq!(
            place((293, 10), (100, 120), &screens, &occupied),
            Some((400, 10))
        );
        assert_eq!(
            place((293, 50), (100, 120), &screens, &occupied),
            Some((300, 120))
        );
    }

    #[test]
    fn left_monitor_can_have_negative_x_and_y() {
        let screens = [(-1600, -200, 1600, 900), (0, 0, 1920, 1080)];
        assert_eq!(
            place((-1300, -100), (80, 90), &screens, &[]),
            Some((-1300, -100))
        );
        assert_eq!(
            place((-30, -160), (80, 90), &screens, &[]),
            Some((-80, -160))
        );
    }

    #[test]
    fn nearest_visible_position_can_be_on_another_screen() {
        let screens = [(-800, 0, 800, 600), (100, 0, 800, 600)];
        assert_eq!(
            place((-100, 250), (80, 90), &screens, &screens[..1]),
            Some((100, 250))
        );
        assert_eq!(place((80, 250), (80, 90), &screens, &[]), Some((100, 250)));
    }

    #[test]
    fn narrow_gap_and_overlapping_obstacles() {
        let screens = [(0, 0, 401, 101)];
        let walls = [(0, 0, 130, 101), (10, 0, 138, 101), (228, 0, 173, 101)];
        assert_eq!(place((0, 0), (80, 101), &screens, &walls), Some((148, 0)));
        assert_eq!(place((0, 0), (81, 101), &screens, &walls), None);
    }

    #[test]
    fn no_space_or_invalid_dimensions() {
        let screens = [(10, 20, 180, 100)];
        assert_eq!(place((0, 0), (100, 100), &screens, &screens), None);
        assert_eq!(place((0, 0), (181, 100), &screens, &[]), None);
        assert_eq!(place((0, 0), (0, 100), &screens, &[]), None);
        assert_eq!(place((0, 0), (1, 1), &[], &[]), None);
        assert_eq!(
            place((0, 0), (180, 100), &screens, &[(10, 20, -1, 20)]),
            Some((10, 20))
        );
    }

    #[test]
    fn large_virtual_coordinates_do_not_overflow() {
        let (lo, hi) = (i32::MIN, i32::MAX);
        let screens = [(hi - 10, hi - 10, 11, 11)];
        assert_eq!(
            place((lo, lo), (2, 2), &screens, &[(lo, lo, 3, 3)]),
            Some((hi - 10, hi - 10))
        );
        assert_eq!(
            place((hi, hi), (2, 2), &screens, &[(hi, hi, 1, 1)]),
            Some((hi - 2, hi - 1))
        );
    }
}
