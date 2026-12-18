// Use the closest candidate independently on each axis, in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Edges(pub i32, pub i32, pub i32, pub i32);
pub fn offset(rect: Edges, work: Edges, others: &[Edges], dpi: u32) -> (i32, i32) {
    let Edges(l, t, r, b) = rect;
    let scale = |n: u32| ((n * dpi.clamp(72, 768) + 48) / 96) as i32;
    let gap = scale(12);
    let threshold = scale(9);
    let mut dx = threshold + 1;
    let mut dy = threshold + 1;
    let nearest = |best: &mut i32, v: i32| {
        if v.abs() < best.abs() {
            *best = v
        }
    };
    for x in [work.0 - l, work.2 - r] {
        nearest(&mut dx, x)
    }
    for y in [work.1 - t, work.3 - b] {
        nearest(&mut dy, y)
    }
    for &Edges(x, y, u, v) in others {
        if t <= v + gap + threshold && b >= y - gap - threshold {
            for delta in [x - l, u - r, u + gap - l, x - gap - r] {
                nearest(&mut dx, delta)
            }
        }
        if l <= u + gap + threshold && r >= x - gap - threshold {
            for delta in [y - t, v - b, v + gap - t, y - gap - b] {
                nearest(&mut dy, delta)
            }
        }
    }
    let use_near = |d: i32| if d.abs() <= threshold { d } else { 0 };
    (use_near(dx), use_near(dy))
}
#[cfg(test)]
mod tests {
    use super::*;
    const AREA: Edges = Edges(0, 0, 1920, 1040);
    const OTHER: Edges = Edges(100, 100, 500, 330);
    #[test]
    fn side_by_side() {
        assert_eq!(
            offset(Edges(508, 105, 918, 335), AREA, &[OTHER], 96),
            (4, -5)
        );
    }
    #[test]
    fn negative_and_scaled() {
        assert_eq!(
            offset(
                Edges(-1910, 10, -1400, 530),
                Edges(-1920, 0, 0, 1040),
                &[],
                144
            ),
            (-10, -10)
        );
    }
    #[test]
    fn free_and_off_axis() {
        assert_eq!(
            offset(Edges(507, 760, 932, 980), AREA, &[OTHER], 96),
            (0, 0)
        );
    }
    #[test]
    fn nearest() {
        assert_eq!(
            offset(Edges(103, 345, 505, 573), AREA, &[OTHER], 96),
            (-3, -3)
        );
    }
}
