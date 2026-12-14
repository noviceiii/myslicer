use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangeItem {
    pub id: String,
    pub width: f64,
    pub depth: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub id: String,
    pub center_x: f64,
    pub center_y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangeOutput {
    pub placed: Vec<Placed>,
    pub unplaced: Vec<String>,
}

/// Shelf packer. Coordinates are millimeters from the front-left of the plate.
/// Returned points are the center of each footprint. Items that do not fit are
/// listed in `unplaced` instead of being stacked on top of something else.
pub fn arrange(
    items: &[ArrangeItem],
    plate_width: f64,
    plate_depth: f64,
    gap: f64,
) -> CoreResult<ArrangeOutput> {
    if !(plate_width.is_finite() && plate_depth.is_finite() && gap.is_finite()) || gap < 0.0 {
        return Err(CoreError::Message(
            "Arrange needs a finite plate and a gap that is zero or positive.".into(),
        ));
    }
    let mut ordered: Vec<&ArrangeItem> = items.iter().collect();
    ordered.sort_by(|a, b| {
        b.depth
            .partial_cmp(&a.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut placed = Vec::new();
    let mut unplaced = Vec::new();
    let mut cursor_x = gap;
    let mut cursor_y = gap;
    let mut shelf_depth = 0.0;
    for item in ordered {
        if !(item.width.is_finite() && item.depth.is_finite())
            || item.width <= 0.0
            || item.depth <= 0.0
        {
            return Err(CoreError::Message(format!(
                "Cannot arrange '{}' because its footprint is not a positive size.",
                item.id
            )));
        }
        if item.width + gap * 2.0 > plate_width || item.depth + gap * 2.0 > plate_depth {
            unplaced.push(item.id.clone());
            continue;
        }
        if cursor_x + item.width + gap > plate_width {
            cursor_y += shelf_depth + gap;
            cursor_x = gap;
            shelf_depth = 0.0;
        }
        if cursor_y + item.depth + gap > plate_depth {
            unplaced.push(item.id.clone());
            continue;
        }
        placed.push(Placed {
            id: item.id.clone(),
            center_x: cursor_x + item.width / 2.0,
            center_y: cursor_y + item.depth / 2.0,
        });
        cursor_x += item.width + gap;
        shelf_depth = shelf_depth.max(item.depth);
    }
    Ok(ArrangeOutput { placed, unplaced })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_two_cubes_side_by_side() {
        let items = vec![
            ArrangeItem {
                id: "a".into(),
                width: 10.0,
                depth: 10.0,
            },
            ArrangeItem {
                id: "b".into(),
                width: 10.0,
                depth: 10.0,
            },
        ];
        let result = arrange(&items, 40.0, 40.0, 2.0).unwrap();
        assert!(result.unplaced.is_empty());
        assert!((result.placed[0].center_x - 7.0).abs() < 1e-9);
        assert!((result.placed[1].center_x - 19.0).abs() < 1e-9);
        assert!((result.placed[0].center_y - result.placed[1].center_y).abs() < 1e-9);
    }

    #[test]
    fn reports_an_object_that_does_not_fit_the_plate() {
        let items = vec![ArrangeItem {
            id: "huge".into(),
            width: 300.0,
            depth: 10.0,
        }];
        let result = arrange(&items, 256.0, 256.0, 2.0).unwrap();
        assert_eq!(result.unplaced, vec!["huge".to_string()]);
        assert!(result.placed.is_empty());
    }
}
