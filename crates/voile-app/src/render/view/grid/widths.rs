use crate::render::select::Extent;

const FLOOR_CAP: f32 = 2.0;

pub(super) fn count(items: usize) -> f32 {
    f32::from(u16::try_from(items).unwrap_or(u16::MAX))
}

pub(super) fn distribute(columns: &[Extent], available: f32) -> Vec<f32> {
    let natural: Vec<f32> = columns
        .iter()
        .map(|column| column.max.max(column.min))
        .collect();
    if natural.iter().sum::<f32>() <= available || columns.is_empty() {
        return natural;
    }
    let available = available.max(0.0);
    let mut widths: Vec<Option<f32>> = vec![None; columns.len()];
    let left = fix_short_columns(&natural, &mut widths, available);
    let open: Vec<usize> = (0..columns.len())
        .filter(|&index| widths[index].is_none())
        .collect();
    let cap = available / count(columns.len()) * FLOOR_CAP;
    let floor = |index: usize| match columns[index].min {
        word if word <= cap => word.min(natural[index]),
        _ => 0.0,
    };
    let floors: f32 = open.iter().map(|&index| floor(index)).sum();
    if floors >= left {
        let scale = if floors > 0.0 { left / floors } else { 0.0 };
        for &index in &open {
            widths[index] = Some(floor(index) * scale);
        }
    } else {
        share_by_content(&natural, floor, open, left, &mut widths);
    }
    widths.into_iter().map(Option::unwrap_or_default).collect()
}

fn share_by_content(
    natural: &[f32],
    floor: impl Fn(usize) -> f32,
    mut open: Vec<usize>,
    mut left: f32,
    widths: &mut [Option<f32>],
) {
    loop {
        let content: f32 = open.iter().map(|&index| natural[index]).sum();
        let proposed = |index: usize| left * natural[index] / content;
        let (narrow, wide): (Vec<usize>, Vec<usize>) = open
            .iter()
            .partition(|&&index| proposed(index) < floor(index));
        if narrow.is_empty() {
            for index in wide {
                widths[index] = Some(proposed(index));
            }
            return;
        }
        for index in narrow {
            widths[index] = Some(floor(index));
            left -= floor(index);
        }
        open = wide;
    }
}

fn fix_short_columns(natural: &[f32], widths: &mut [Option<f32>], available: f32) -> f32 {
    let mut left = available;
    loop {
        let open = widths.iter().filter(|width| width.is_none()).count();
        if open == 0 {
            return left;
        }
        let share = left / count(open);
        let mut fixed = false;
        for (width, &natural) in widths.iter_mut().zip(natural) {
            if width.is_none() && natural <= share {
                *width = Some(natural);
                left -= natural;
                fixed = true;
            }
        }
        if !fixed {
            return left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(min: f32, max: f32) -> Extent {
        Extent { min, max }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_table_that_fits_keeps_its_natural_widths() {
        let widths = distribute(&[extent(10.0, 40.0), extent(20.0, 100.0)], 500.0);
        assert_eq!(widths, [40.0, 100.0]);
    }

    #[test]
    fn short_columns_keep_their_width_and_long_ones_share_the_rest() {
        let columns = [
            extent(20.0, 20.0),
            extent(30.0, 900.0),
            extent(25.0, 40.0),
            extent(40.0, 300.0),
        ];
        let widths = distribute(&columns, 500.0);
        assert_eq!(widths[0], 20.0);
        assert_eq!(widths[2], 40.0);
        assert!(close(widths.iter().sum(), 500.0), "{widths:?}");
        assert!(widths[1] > widths[3], "{widths:?}");
        assert!(widths[1] < 900.0 && widths[3] < 300.0, "{widths:?}");
    }

    #[test]
    fn every_column_holds_its_longest_word_when_there_is_room() {
        let columns = [extent(120.0, 130.0), extent(10.0, 2000.0)];
        let widths = distribute(&columns, 400.0);
        assert!(widths[0] >= 120.0, "{widths:?}");
        assert!(close(widths.iter().sum(), 400.0), "{widths:?}");
    }

    #[test]
    fn the_longest_word_wins_over_a_smaller_proportional_share() {
        let columns = [
            extent(150.0, 400.0),
            extent(10.0, 2000.0),
            extent(10.0, 2000.0),
        ];
        let widths = distribute(&columns, 450.0);
        assert!(close(widths[0], 150.0), "{widths:?}");
        assert!(
            close(widths[1], 150.0) && close(widths[2], 150.0),
            "{widths:?}"
        );
    }

    #[test]
    fn a_word_far_wider_than_the_average_is_capped_and_breaks() {
        let columns = [
            extent(900.0, 900.0),
            extent(20.0, 600.0),
            extent(20.0, 600.0),
        ];
        let widths = distribute(&columns, 300.0);
        assert!(close(widths.iter().sum(), 300.0), "{widths:?}");
        assert!(widths[0] <= 200.0 + 0.01, "{widths:?}");
        assert!(widths[1] >= 20.0 && widths[2] >= 20.0, "{widths:?}");
    }

    #[test]
    fn words_that_cannot_all_fit_are_shrunk_in_proportion() {
        let columns = [extent(300.0, 300.0), extent(300.0, 300.0)];
        let widths = distribute(&columns, 200.0);
        assert!(
            close(widths[0], 100.0) && close(widths[1], 100.0),
            "{widths:?}"
        );
    }

    #[test]
    fn no_room_at_all_gives_zero_widths_instead_of_negative_ones() {
        let widths = distribute(&[extent(10.0, 50.0), extent(10.0, 50.0)], -30.0);
        assert!(widths.iter().all(|&width| width >= 0.0), "{widths:?}");
    }
}
