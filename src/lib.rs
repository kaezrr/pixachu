#![feature(str_as_str)]

use std::ops::Range;

use clap::Parser;
use image::{DynamicImage, ImageBuffer, Rgb};

#[must_use]
pub fn apply_pixel_sort_filter(mut image: DynamicImage, settings: SortSettings) -> DynamicImage {
    if settings.direction == SortDirection::Vertically {
        image = image.rotate90();
    }

    let mut rgb = image.to_rgb8();
    let spans = calculate_spans(&image);
    sort_spans(&mut rgb, &spans, settings);

    let mut final_image = DynamicImage::from(rgb);
    if settings.direction == SortDirection::Vertically {
        final_image = final_image.rotate270();
    }

    final_image
}

#[derive(Debug, Parser)]
pub struct Args {
    #[arg(short, long)]
    pub image: std::path::PathBuf,

    #[arg(short, long)]
    pub out: std::path::PathBuf,

    #[arg(long, value_enum, default_value_t = SortDirection::Horizontally)]
    pub sort_direction: SortDirection,

    #[arg(long, value_enum, default_value_t = SortBy::Hue)]
    pub sort_by: SortBy,

    #[arg(long, default_value_t = false)]
    pub sort_descending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum SortDirection {
    Horizontally,
    Vertically,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum SortBy {
    Red,
    Green,
    Blue,
    Luminance,
    Saturation,
    Hue,
}

#[derive(Debug, Clone, Copy)]
pub struct SortSettings {
    pub direction: SortDirection,
    pub by: SortBy,
    pub descending: bool,
}

fn within_luma_range(luma: u8) -> bool {
    const MIN: f32 = 0.25;
    const MAX: f32 = 0.75;
    let value = f32::from(luma) / 255.0;
    (MIN..=MAX).contains(&value)
}

#[derive(Debug, Clone, Copy)]
struct Span {
    row: u32,
    start: u32,
    end: u32,
}

impl Span {
    const fn as_range(&self, width: u32) -> Range<usize> {
        let start = (width * self.row + self.start) as usize;
        let end = (width * self.row + self.end) as usize;
        start..end
    }
}

fn calculate_spans(image: &DynamicImage) -> Vec<Span> {
    let mut luma = image.to_luma8();

    for pixel in luma.pixels_mut() {
        pixel.0[0] = u8::from(within_luma_range(pixel.0[0])) * 0xFF;
    }

    let mut spans = Vec::new();
    let width = luma.width();

    for (_, row) in luma.enumerate_rows() {
        let mut current_span: Option<Span> = None;

        for (x, row, pixel) in row {
            // Check if white
            if pixel.0[0] == u8::MAX {
                if current_span.is_none() {
                    current_span = Some(Span {
                        row,
                        start: x,
                        end: width,
                    });
                }
            } else if let Some(mut span) = current_span.take() {
                span.end = x;
                spans.push(span);
            }
        }

        if let Some(span) = current_span.take() {
            spans.push(span);
        }
    }

    spans
}

fn sort_spans(image: &mut ImageBuffer<Rgb<u8>, Vec<u8>>, spans: &[Span], settings: SortSettings) {
    let width = image.width();

    let slice: &mut [Pixel] = bytemuck::cast_slice_mut(image.as_mut_slice());
    let sort_key = |pixel: &Pixel| match settings.by {
        SortBy::Red => pixel.red(),
        SortBy::Green => pixel.green(),
        SortBy::Blue => pixel.blue(),
        SortBy::Luminance => pixel.luminance(),
        SortBy::Saturation => pixel.saturation(),
        SortBy::Hue => pixel.hue(),
    };

    for span in spans {
        let range = span.as_range(width);
        if settings.descending {
            slice[range].sort_unstable_by_key(|pixel| std::cmp::Reverse(sort_key(pixel)));
        } else {
            slice[range].sort_unstable_by_key(sort_key);
        }
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Pixel {
    r: u8,
    g: u8,
    b: u8,
}

impl Pixel {
    fn red(self) -> u32 {
        u32::from(self.r)
    }

    fn green(self) -> u32 {
        u32::from(self.g)
    }

    fn blue(self) -> u32 {
        u32::from(self.b)
    }

    fn luminance(self) -> u32 {
        2126 * u32::from(self.r) + 7152 * u32::from(self.g) + 722 * u32::from(self.b)
    }

    fn saturation(self) -> u32 {
        let c_min = self.r.min(self.g).min(self.b);
        let c_max = self.r.max(self.g).max(self.b);
        if c_max == 0 {
            0
        } else {
            u32::from(c_max - c_min) / u32::from(c_max)
        }
    }

    fn hue(self) -> u32 {
        let c_min = self.r.min(self.g).min(self.b);
        let c_max = self.r.max(self.g).max(self.b);
        let delta = i32::from(c_max - c_min);

        if delta == 0 {
            return 0;
        }

        let mut raw: i32;
        if self.r == c_max {
            raw = (60_000 * (i32::from(self.g) - i32::from(self.b))) / delta;
        } else if self.g == c_max {
            raw = 120_000 + (60_000 * (i32::from(self.b) - i32::from(self.r))) / delta;
        } else {
            raw = 240_000 + (60_000 * (i32::from(self.r) - i32::from(self.g))) / delta;
        }

        if raw.is_negative() {
            raw += 360_000; // Wrap around the circle
        }

        raw.cast_unsigned()
    }
}
