//! The colours of a picture with a colour profile, as the sRGB colours that
//! the pages and the PDF show (Phase 17). The profile itself isn't kept.

use image::{DynamicImage, RgbaImage};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformExecutor, TransformOptions};

/// Largest profile looked at, in bytes. A phone's takes half a kilobyte.
const MAX_PROFILE: usize = 4 * 1024 * 1024;
/// A profile that changes no colour by more than this is sRGB.
const SAME: u8 = 2;

/// `img` in sRGB, and whether that changed it. A profile that can't be read,
/// or is for inks or greys, leaves the picture as it is.
pub(crate) fn to_srgb(img: DynamicImage, profile: &[u8]) -> (DynamicImage, bool) {
    let Some(change) = change(profile) else {
        return (img, false);
    };
    let alpha = img.color().has_alpha();
    let was = img.to_rgba8();
    let (w, h) = was.dimensions();
    let mut now = vec![0; was.as_raw().len()];
    if change.transform(was.as_raw(), &mut now).is_err() {
        return (img, false);
    }
    let now = RgbaImage::from_raw(w, h, now).map(DynamicImage::ImageRgba8);
    match now {
        Some(now) if alpha => (now, true),
        Some(now) => (DynamicImage::ImageRgb8(now.into_rgb8()), true),
        None => (img, false),
    }
}

/// How the profile's colours become sRGB; `None` when they are sRGB already.
fn change(profile: &[u8]) -> Option<std::sync::Arc<dyn TransformExecutor<u8> + Send + Sync>> {
    if profile.len() > MAX_PROFILE {
        return None;
    }
    let from = ColorProfile::new_from_slice(profile).ok()?;
    if from.color_space != DataColorSpace::Rgb {
        return None;
    }
    let to = ColorProfile::new_srgb();
    let options = TransformOptions::default();
    let change = from
        .create_transform_8bit(Layout::Rgba, &to, Layout::Rgba, options)
        .ok()?;
    let steps = || (0..=255u8).step_by(51);
    let some: Vec<u8> = steps()
        .flat_map(|r| steps().flat_map(move |g| steps().flat_map(move |b| [r, g, b, 255])))
        .collect();
    let mut changed = vec![0; some.len()];
    change.transform(&some, &mut changed).ok()?;
    let same = some
        .iter()
        .zip(&changed)
        .all(|(a, b)| a.abs_diff(*b) <= SAME);
    (!same).then_some(change)
}
