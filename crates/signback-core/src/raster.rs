//! Small raster helpers: grey and colour images, bilinear sampling, square
//! dilation, sliding minimum and connected components.

/// A grey image, 0.0 = black, 1.0 = white.
#[derive(Debug, Clone)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

/// A colour image, channels 0.0 to 1.0.
#[derive(Debug, Clone)]
pub struct Rgb {
    pub w: usize,
    pub h: usize,
    pub v: Vec<[f32; 3]>,
}

/// A yes/no mask.
#[derive(Debug, Clone)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub v: Vec<bool>,
}

/// Rec. 709 luma.
pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Max minus min of the channels: how coloured a pixel is.
pub fn chroma(c: [f32; 3]) -> f32 {
    let hi = c[0].max(c[1]).max(c[2]);
    let lo = c[0].min(c[1]).min(c[2]);
    hi - lo
}

impl Rgb {
    /// No picture.
    pub fn empty() -> Self {
        Self::new(0, 0)
    }

    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            v: vec![[1.0; 3]; w * h],
        }
    }

    pub fn gray(&self) -> Gray {
        Gray {
            w: self.w,
            h: self.h,
            v: self.v.iter().map(|&c| luma(c)).collect(),
        }
    }

    /// Bilinear sample at pixel coordinates (pixel centres at +0.5).
    /// `None` outside the image.
    pub fn sample(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let fx = x - 0.5;
        let fy = y - 0.5;
        if !(fx > -0.5 && fy > -0.5 && fx < self.w as f64 - 0.5 && fy < self.h as f64 - 0.5) {
            return None;
        }
        let x0 = fx.floor().max(0.0) as usize;
        let y0 = fy.floor().max(0.0) as usize;
        let x1 = (x0 + 1).min(self.w - 1);
        let y1 = (y0 + 1).min(self.h - 1);
        let ax = (fx - x0 as f64).clamp(0.0, 1.0) as f32;
        let ay = (fy - y0 as f64).clamp(0.0, 1.0) as f32;
        let p = |x: usize, y: usize| self.v[y * self.w + x];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        let mut out = [0.0; 3];
        for i in 0..3 {
            let top = a[i] + (b[i] - a[i]) * ax;
            let bottom = c[i] + (d[i] - c[i]) * ax;
            out[i] = top + (bottom - top) * ay;
        }
        Some(out)
    }
}

impl Gray {
    pub fn get(&self, x: usize, y: usize) -> f32 {
        self.v[y * self.w + x]
    }

    pub fn threshold(&self, below: f32) -> Mask {
        Mask {
            w: self.w,
            h: self.h,
            v: self.v.iter().map(|&p| p < below).collect(),
        }
    }

    /// Minimum over the (2r+1)² square around each pixel: the darkest
    /// printed value within `r` pixels.
    pub fn min_filter(&self, r: usize) -> Gray {
        let (w, h) = (self.w, self.h);
        let mut tmp = vec![1.0f32; w * h];
        for y in 0..h {
            let row = &self.v[y * w..(y + 1) * w];
            for x in 0..w {
                let lo = x.saturating_sub(r);
                let hi = (x + r).min(w - 1);
                tmp[y * w + x] = row[lo..=hi].iter().copied().fold(1.0, f32::min);
            }
        }
        let mut out = vec![1.0f32; w * h];
        for y in 0..h {
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            for x in 0..w {
                let mut m = 1.0f32;
                for yy in lo..=hi {
                    m = m.min(tmp[yy * w + x]);
                }
                out[y * w + x] = m;
            }
        }
        Gray { w, h, v: out }
    }
}

impl Mask {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            v: vec![false; w * h],
        }
    }

    pub fn count(&self) -> usize {
        self.v.iter().filter(|&&b| b).count()
    }

    pub fn and(&self, other: &Mask) -> Mask {
        self.zip(other, |a, b| a && b)
    }

    pub fn and_not(&self, other: &Mask) -> Mask {
        self.zip(other, |a, b| a && !b)
    }

    pub fn or(&self, other: &Mask) -> Mask {
        self.zip(other, |a, b| a || b)
    }

    fn zip(&self, other: &Mask, f: impl Fn(bool, bool) -> bool) -> Mask {
        Mask {
            w: self.w,
            h: self.h,
            v: self
                .v
                .iter()
                .zip(&other.v)
                .map(|(&a, &b)| f(a, b))
                .collect(),
        }
    }

    /// Square dilation by `r` pixels (separable, linear time).
    pub fn dilate(&self, r: usize) -> Mask {
        if r == 0 {
            return self.clone();
        }
        let (w, h) = (self.w, self.h);
        let mut tmp = vec![false; w * h];
        let mut prefix = vec![0u32; w.max(h) + 1];
        for y in 0..h {
            for x in 0..w {
                prefix[x + 1] = prefix[x] + u32::from(self.v[y * w + x]);
            }
            for x in 0..w {
                let lo = x.saturating_sub(r);
                let hi = (x + r + 1).min(w);
                tmp[y * w + x] = prefix[hi] > prefix[lo];
            }
        }
        let mut out = vec![false; w * h];
        for x in 0..w {
            for y in 0..h {
                prefix[y + 1] = prefix[y] + u32::from(tmp[y * w + x]);
            }
            for y in 0..h {
                let lo = y.saturating_sub(r);
                let hi = (y + r + 1).min(h);
                out[y * w + x] = prefix[hi] > prefix[lo];
            }
        }
        Mask { w, h, v: out }
    }
}

/// One 8-connected group of set pixels.
#[derive(Debug, Clone)]
pub struct Component {
    pub area: usize,
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    /// Pixel indices (y * w + x).
    pub pixels: Vec<usize>,
}

impl Component {
    pub fn width(&self) -> usize {
        self.x1 - self.x0 + 1
    }
    pub fn height(&self) -> usize {
        self.y1 - self.y0 + 1
    }
}

/// 8-connected components of `mask`, skipping any with more than
/// `max_area` pixels (their pixel lists are not kept).
pub fn components(mask: &Mask, max_area: usize) -> Vec<Component> {
    let (w, h) = (mask.w, mask.h);
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask.v[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let mut c = Component {
            area: 0,
            x0: usize::MAX,
            y0: usize::MAX,
            x1: 0,
            y1: 0,
            pixels: Vec::new(),
        };
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            c.area += 1;
            c.x0 = c.x0.min(x);
            c.y0 = c.y0.min(y);
            c.x1 = c.x1.max(x);
            c.y1 = c.y1.max(y);
            if c.area <= max_area {
                c.pixels.push(i);
            }
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let nx = x as i64 + dx;
                    let ny = y as i64 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask.v[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if c.area <= max_area {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dilate_and_components() {
        let mut m = Mask::new(10, 10);
        m.v[5 * 10 + 5] = true;
        let d = m.dilate(2);
        assert_eq!(d.count(), 25);
        let c = components(&d, usize::MAX);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].width(), c[0].height()), (5, 5));
    }

    #[test]
    fn min_filter_spreads_dark() {
        let mut g = Gray {
            w: 9,
            h: 9,
            v: vec![1.0; 81],
        };
        g.v[4 * 9 + 4] = 0.0;
        let m = g.min_filter(1);
        assert_eq!(m.v.iter().filter(|&&p| p == 0.0).count(), 9);
    }
}
