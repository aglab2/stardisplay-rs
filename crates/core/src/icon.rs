use std::io::Cursor;

const SVG_SIZE: u32 = 64;
const MAX_SIZE: u32 = 4096;
const REDUCED_SIZE: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a usable image: {0}")]
pub struct BadImage(String);

#[derive(Clone, PartialEq, Eq)]
pub struct Icon {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl std::fmt::Debug for Icon {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Icon({}x{})", self.width, self.height)
    }
}

impl Default for Icon {
    fn default() -> Self {
        Self::decode(include_bytes!("../assets/gold_star.png")).expect("the bundled icon is valid")
    }
}

impl Icon {
    pub fn decode(data: &[u8]) -> Result<Self, BadImage> {
        if image::guess_format(data).is_err() {
            return Self::decode_svg(data);
        }
        let mut reader =
            image::ImageReader::new(Cursor::new(data)).with_guessed_format().map_err(|e| BadImage(e.to_string()))?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIZE);
        limits.max_image_height = Some(MAX_SIZE);
        reader.limits(limits);
        let image = reader.decode().map_err(|e| BadImage(e.to_string()))?.into_rgba8();
        Ok(Self { width: image.width(), height: image.height(), rgba: image.into_raw() })
    }

    fn decode_svg(data: &[u8]) -> Result<Self, BadImage> {
        use resvg::{tiny_skia, usvg};
        let tree = usvg::Tree::from_data(data, &usvg::Options::default()).map_err(|e| BadImage(e.to_string()))?;
        let mut pixmap = tiny_skia::Pixmap::new(SVG_SIZE, SVG_SIZE).expect("the size is not zero");
        let size = tree.size();
        let scale = SVG_SIZE as f32 / size.width().max(size.height());
        let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
            (SVG_SIZE as f32 - size.width() * scale) / 2.0,
            (SVG_SIZE as f32 - size.height() * scale) / 2.0,
        );
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        let rgba = pixmap.pixels().iter().map(|p| p.demultiply());
        let rgba = rgba.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
        Ok(Self { width: SVG_SIZE, height: SVG_SIZE, rgba })
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut png = Vec::new();
        image::write_buffer_with_format(
            &mut Cursor::new(&mut png),
            &self.rgba,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .expect("the buffer matches the size, and writing to memory cannot fail");
        png
    }

    pub fn from_rgba16(texture: &[u8; 512]) -> Self {
        let channel = |bits: u16| ((bits & 31) << 3 | (bits & 31) >> 2) as u8;
        let pixels = texture.chunks_exact(2).map(|p| u16::from_be_bytes([p[0], p[1]]));
        let rgba = pixels.flat_map(|p| [channel(p >> 11), channel(p >> 6), channel(p >> 1), (p & 1) as u8 * 255]);
        Self { width: 16, height: 16, rgba: rgba.collect() }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    fn map(&self, f: impl Fn([u8; 3]) -> [u8; 3]) -> Self {
        let pixels = self.rgba.as_chunks::<4>().0.iter();
        let rgba = pixels.flat_map(|&[r, g, b, a]| {
            let [r, g, b] = f([r, g, b]);
            [r, g, b, a]
        });
        Self { rgba: rgba.collect(), ..*self }
    }

    pub fn desaturated(&self) -> Self {
        self.map(|rgb| {
            let (min, max) = (rgb.iter().min(), rgb.iter().max());
            let (min, max) = (*min.expect("three channels") as f64, *max.expect("three channels") as f64);
            let grey = (min / 255.0 + max / 255.0) / 2.0;
            [to_byte(grey); 3]
        })
    }

    pub fn inverted(&self) -> Self {
        self.map(|rgb| rgb.map(|c| 255 - c))
    }

    pub fn saturated(&self) -> Self {
        self.map(|rgb| {
            let (h, s, l) = to_hsl(rgb);
            from_hsl(h, (s + 0.1).min(1.0), l)
        })
    }

    pub fn hue(&self) -> f64 {
        let pixels = self.rgba.as_chunks::<4>().0;
        let average = |channel: usize| {
            let sum: u64 = pixels.iter().map(|pixel| pixel[channel] as u64).sum();
            (sum / pixels.len().max(1) as u64) as u8
        };
        to_hsl([average(0), average(1), average(2)]).0 / 6.0
    }

    pub fn with_hue(&self, hue: f64) -> Self {
        let shift = hue - self.hue();
        self.map(|rgb| {
            let (h, s, l) = to_hsl(rgb);
            let mut h = h / 6.0 + shift;
            if h < 0.0 {
                h += 1.0;
            }
            if h > 1.0 {
                h -= 1.0;
            }
            from_hsl(h * 6.0, s, l)
        })
    }

    pub fn reduced(&self) -> Self {
        if (self.width, self.height) == (REDUCED_SIZE, REDUCED_SIZE) {
            return self.clone();
        }
        let scaled = |pixel: &[u8; 4]| {
            // Half of the range is left free, because the filter overshoots and `resize` clips at 1
            let alpha = pixel[3] as f32 / 255.0 / 2.0;
            [pixel[0], pixel[1], pixel[2]].map(|c| c as f32 / 255.0 * alpha).into_iter().chain([alpha])
        };
        let pixels = self.rgba.as_chunks::<4>().0.iter().flat_map(scaled).collect();
        let image =
            image::Rgba32FImage::from_raw(self.width, self.height, pixels).expect("the buffer matches the size");
        let filter = image::imageops::FilterType::CatmullRom;
        let small = image::imageops::resize(&image, REDUCED_SIZE, REDUCED_SIZE, filter);
        let rgba = small.pixels().flat_map(|pixel| {
            let [r, g, b, alpha] = pixel.0;
            let color = |c: f32| if alpha > 0.0 { c / alpha } else { 0.0 };
            [color(r), color(g), color(b), alpha * 2.0].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
        });
        Self { width: REDUCED_SIZE, height: REDUCED_SIZE, rgba: rgba.collect() }
    }

    pub fn hollowed(&self, size: i32) -> Self {
        let mut result = self.clone();
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let offsets = (-size..=size).flat_map(|dy| (-size..=size).map(move |dx| (dx, dy)));
                let around = offsets.filter(|&o| o != (0, 0)).filter_map(|(dx, dy)| self.alpha(x + dx, y + dy));
                let (total, clear) = around.fold((0, 0), |(n, c), alpha| (n + 1, c + (alpha != 255) as u32));
                if clear != total {
                    let at = (y as usize * self.width as usize + x as usize) * 4 + 3;
                    result.rgba[at] = (clear as f32 / total as f32 * 255.0) as u8;
                }
            }
        }
        result
    }

    fn alpha(&self, x: i32, y: i32) -> Option<u8> {
        let inside = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        inside.then(|| self.rgba[(y as usize * self.width as usize + x as usize) * 4 + 3])
    }

    pub fn outline(&self) -> Self {
        let mut alpha: Vec<u32> = self.rgba.iter().skip(3).step_by(4).map(|&a| a as u32).collect();
        if self.width >= 2 && self.height >= 2 {
            for _ in 0..10 {
                alpha = blur(&alpha, self.width as usize, self.height as usize);
            }
        }
        Self { rgba: alpha.iter().flat_map(|&a| [255, 0, 0, a as u8]).collect(), ..*self }
    }
}

fn blur(alpha: &[u32], width: usize, height: usize) -> Vec<u32> {
    let at = |x: usize, y: usize| y * width + x;
    let (right, bottom) = (width - 1, height - 1);
    let mut out = vec![0; alpha.len()];
    for y in 1..bottom {
        for x in 1..right {
            let around = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| at(x, y)));
            // The original counts the upper left neighbour twice and leaves out the lower left
            let sum = around.map(|i| alpha[i]).sum::<u32>() + alpha[at(x - 1, y - 1)] - alpha[at(x - 1, y + 1)];
            out[at(x, y)] = sum / 9;
        }
    }
    for (x, inner_x) in [(0, 1), (right, right - 1)] {
        for (y, inner_y) in [(0, 1), (bottom, bottom - 1)] {
            out[at(x, y)] = (alpha[at(x, y)] + alpha[at(x, inner_y)] + alpha[at(inner_x, y)]) / 3;
        }
    }
    for x in 1..right {
        for (y, inner) in [(0, 1), (bottom, bottom - 1)] {
            let sum: u32 = (x - 1..=x + 1).map(|x| out[at(x, y)] + out[at(x, inner)]).sum();
            out[at(x, y)] = sum / 6;
        }
    }
    for y in 1..bottom {
        for (x, inner) in [(0, 1), (right, right - 1)] {
            let sum: u32 = (y - 1..=y + 1).map(|y| out[at(x, y)] + out[at(inner, y)]).sum();
            out[at(x, y)] = sum / 6;
        }
    }
    out
}

fn to_byte(value: f64) -> u8 {
    (value * 255.0).round_ties_even() as u8
}

fn to_hsl(rgb: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = rgb.map(|c| c as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, range) = ((min + max) / 2.0, max - min);
    if l <= 0.0 || range <= 0.0 {
        return (0.0, 0.0, l);
    }
    let s = range / if l <= 0.5 { max + min } else { 2.0 - max - min };
    let [r2, g2, b2] = [r, g, b].map(|c| (max - c) / range);
    let h = if r == max {
        if g == min { 5.0 + b2 } else { 1.0 - g2 }
    } else if g == max {
        if b == min { 1.0 + r2 } else { 3.0 - b2 }
    } else if r == min {
        3.0 + g2
    } else {
        5.0 - r2
    };
    (h, s, l)
}

fn from_hsl(h: f64, s: f64, l: f64) -> [u8; 3] {
    let max = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    if max <= 0.0 {
        return [to_byte(l); 3];
    }
    let min = l + l - max;
    let step = (max - min) * h.fract();
    let (rising, falling) = (min + step, max - step);
    let rgb = match h as u32 {
        0 => [max, rising, min],
        1 => [falling, max, min],
        2 => [min, max, rising],
        3 => [min, falling, max],
        4 => [rising, min, max],
        5 => [max, min, falling],
        _ => [l; 3],
    };
    rgb.map(to_byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip() {
        let icon = Icon::default();
        assert_eq!(Icon::decode(&icon.to_png()).unwrap(), icon);
    }

    #[test]
    fn svg_is_drawn() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg>"#;
        let icon = Icon::decode(svg).unwrap();
        assert_eq!(icon.rgba()[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn reducing_keeps_colours_at_transparent_edges() {
        let pixels = (0..40 * 40).flat_map(|i| if i % 40 < 21 { [200, 100, 50, 255] } else { [0, 0, 0, 0] });
        let small = Icon { width: 40, height: 40, rgba: pixels.collect() }.reduced();
        assert_eq!((small.width, small.height, small.rgba.len()), (20, 20, 1600));
        for pixel in small.rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0) {
            assert_eq!(pixel[..3], [200, 100, 50]);
        }
        assert_eq!(Icon::default().reduced().width(), 20);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(Icon::decode(b"not an image").is_err());
        assert!(Icon::decode(b"").is_err());
    }

    #[test]
    fn console_texture_colours() {
        let mut texture = [0; 512];
        texture[..4].copy_from_slice(&[0xf8, 0x01, 0x07, 0xc0]);
        let icon = Icon::from_rgba16(&texture);
        assert_eq!(icon.rgba()[..8], [255, 0, 0, 255, 0, 255, 0, 0]);
    }

    #[test]
    fn tiny_icons_can_be_processed() {
        let png = Icon { width: 1, height: 1, rgba: vec![9; 4] };
        png.outline();
        png.hollowed(2);
    }
}
