use png::{ColorType, Decoder, Limits, Transformations};
use std::io::Cursor;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 8_388_608;

/// Red, green, blue and opacity of each pixel, one byte each, from the upper left.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Picture {
    /// Reads a PNG file.
    pub fn read(file: &[u8]) -> Result<Self, String> {
        if file.len() > MAX_BYTES {
            return Err("the picture is larger than 8 MB".into());
        }
        let mut decoder = Decoder::new_with_limits(
            Cursor::new(file),
            Limits {
                bytes: MAX_PIXELS as usize * 8,
            },
        );
        decoder
            .set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
        let mut reader = decoder
            .read_info()
            .map_err(|error| format!("not a usable PNG picture: {error}"))?;
        let info = reader.info();
        let (width, height) = (info.width, info.height);
        if width > MAX_SIDE
            || height > MAX_SIDE
            || u64::from(width) * u64::from(height) > MAX_PIXELS
        {
            return Err(format!(
                "a picture of {width} x {height} pixels is too large"
            ));
        }
        if info.animation_control.is_some() {
            return Err("animated PNG pictures are not supported; use a sprite sheet".into());
        }
        let size = reader
            .output_buffer_size()
            .ok_or("the picture is too large")?;
        let mut pixels = vec![0; size];
        let frame = reader
            .next_frame(&mut pixels)
            .map_err(|error| format!("the picture is damaged: {error}"))?;
        pixels.truncate(frame.buffer_size());
        // The decoder adds opacity and unpacks palettes, but leaves grey pictures grey.
        if frame.color_type == ColorType::GrayscaleAlpha {
            pixels = pixels
                .chunks_exact(2)
                .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
                .collect();
        }
        if pixels.len() != width as usize * height as usize * 4 {
            return Err("the picture has an unknown colour format".into());
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Whether a pixel is neither solid nor empty, so that what is behind it has to be drawn first.
    pub fn see_through(&self) -> bool {
        self.pixels
            .chunks_exact(4)
            .any(|pixel| !matches!(pixel[3], 0 | 255))
    }

    /// Puts pictures next to each other. Returns the result and where each one starts.
    pub(crate) fn join(pictures: &[&Self]) -> Result<(Self, Vec<u32>), String> {
        let width: u64 = pictures.iter().map(|it| u64::from(it.width)).sum();
        let height = pictures.iter().map(|it| it.height).max().unwrap_or(0);
        if width > u64::from(MAX_SIDE) || width * u64::from(height) > MAX_PIXELS {
            return Err("the pictures of the model are too large together".into());
        }
        let row = width as usize * 4;
        let mut joined = Self {
            width: width as u32,
            height,
            pixels: vec![0; row * height as usize],
        };
        let mut starts = Vec::with_capacity(pictures.len());
        let mut left = 0;
        for picture in pictures {
            let length = picture.width as usize * 4;
            for (y, pixels) in picture.pixels.chunks_exact(length).enumerate() {
                let start = y * row + left * 4;
                joined.pixels[start..start + length].copy_from_slice(pixels);
            }
            starts.push(left as u32);
            left += picture.width as usize;
        }
        Ok((joined, starts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn png(width: u32, height: u32, colour: ColorType, data: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(colour);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn every_colour_format_becomes_the_same_four_bytes() {
        let grey = Picture::read(&png(2, 1, ColorType::Grayscale, &[7, 9])).unwrap();
        assert_eq!(grey.pixels, [7, 7, 7, 255, 9, 9, 9, 255]);
        assert!(!grey.see_through());
        let rgb = Picture::read(&png(1, 1, ColorType::Rgb, &[1, 2, 3])).unwrap();
        assert_eq!(rgb.pixels, [1, 2, 3, 255]);
        let rgba = Picture::read(&png(2, 1, ColorType::Rgba, &[1, 2, 3, 0, 4, 5, 6, 128])).unwrap();
        assert!(rgba.see_through());
    }

    #[test]
    fn other_or_damaged_files_are_refused() {
        assert!(Picture::read(b"GIF89a......").is_err());
        assert!(Picture::read(&[]).is_err());
        let file = png(16, 16, ColorType::Rgba, &[90; 1024]);
        for length in 0..file.len() - 12 {
            assert!(Picture::read(&file[..length]).is_err(), "{length} bytes");
        }
        // The size is read before any memory is reserved for it.
        let mut huge = file;
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        assert!(Picture::read(&huge).is_err());
    }

    #[test]
    fn animated_png_is_refused() {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 1, 1);
        encoder.set_color(ColorType::Rgba);
        encoder.set_animated(2, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0; 4]).unwrap();
        writer.write_image_data(&[0; 4]).unwrap();
        writer.finish().unwrap();
        assert!(Picture::read(&file).unwrap_err().contains("animated"));
    }

    #[test]
    fn pictures_are_joined_side_by_side() {
        let one = Picture {
            width: 1,
            height: 2,
            pixels: vec![1; 8],
        };
        let two = Picture {
            width: 2,
            height: 1,
            pixels: vec![2; 8],
        };
        let (joined, starts) = Picture::join(&[&one, &two]).unwrap();
        assert_eq!((joined.width, joined.height), (3, 2));
        assert_eq!(starts, [0, 1]);
        assert_eq!(joined.pixels[..12], [1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2]);
        assert_eq!(joined.pixels[12..], [1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}
