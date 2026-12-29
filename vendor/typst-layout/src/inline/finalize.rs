use typst_library::introspection::SplitLocator;
use typst_library::layout::Frame;
use typst_utils::Numeric;

use super::*;

/// Turns the selected lines into frames.
#[typst_macros::time]
pub fn finalize(
    engine: &mut Engine,
    p: &Preparation,
    lines: &[Line],
    region: Size,
    expand: bool,
    locator: &mut SplitLocator<'_>,
) -> SourceResult<Fragment> {
    // Determine the resulting width: Full width of the region if we should
    // expand or there's fractional spacing, fit-to-width otherwise.
    let width = if !region.x.is_finite()
        // DocuGrid patch: lines beside a picture have their place in the region.
        || (!expand
            && p.beside.is_none()
            && lines.iter().all(|line| line.fr().is_zero()))
    {
        region.x.min(
            p.config.hanging_indent
                + lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| line.width + p.narrower(i))
                    .max()
                    .unwrap_or_default(),
        )
    } else {
        region.x
    };

    // Stack the lines into one frame per region.
    let mut frames = lines
        .iter()
        .enumerate()
        .map(|(i, line)| commit(engine, p, line, i, width, region.y, locator))
        .collect::<SourceResult<Vec<_>>>()?;

    // DocuGrid patch: a paragraph shorter than its large first letter goes on
    // to the letter's foot.
    if let (Some((n, _)), Some(last)) = (p.drop, frames.last()) {
        let size = Size::new(width, last.height());
        frames.resize_with(n.max(frames.len()), || Frame::soft(size));
    }

    Ok(Fragment::frames(frames))
}
