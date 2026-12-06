#![feature(str_as_str)]

use std::ops::Range;

use clap::Parser;
use image::DynamicImage;

#[must_use]
pub fn apply_pixel_sort_filter(mut image: DynamicImage, settings: SortSettings) -> DynamicImage {
    if settings.direction == SortDirection::Vertically {
        image = image.rotate90();
    }

    let mut rgb = image.to_rgb8();
    let width = image.width() as usize;

    let image = bytemuck::cast_slice_mut(rgb.as_mut_slice());
    let spans = calculate_spans(image, width);
    sort_spans(image, width, &spans, settings);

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

#[expect(clippy::cast_sign_loss, reason = "Casts use positive values")]
fn within_luma_range(luma: u32) -> bool {
    const MIN: u32 = (2_550_000.0 * 0.25) as u32;
    const MAX: u32 = (2_550_000.0 * 0.75) as u32;
    (MIN..=MAX).contains(&luma)
}

#[derive(Debug, Clone, Copy)]
struct Span {
    row: usize,
    start: usize,
    end: usize,
}

impl Span {
    const fn as_range(&self, width: usize) -> Range<usize> {
        let start = width * self.row + self.start;
        let end = width * self.row + self.end;
        start..end
    }
}

fn calculate_spans(image: &[Pixel], width: usize) -> Vec<Span> {
    let mut spans = Vec::new();

    for (row, pixel_row) in image.chunks(width).enumerate() {
        let mut current_span: Option<Span> = None;

        for (start, pixel) in pixel_row.iter().enumerate() {
            // Check if white
            if within_luma_range(pixel.luminance()) {
                if current_span.is_none() {
                    current_span = Some(Span {
                        row,
                        start,
                        end: width,
                    });
                }
            } else if let Some(mut span) = current_span.take() {
                span.end = start;
                spans.push(span);
            }
        }

        if let Some(span) = current_span.take() {
            spans.push(span);
        }
    }

    spans
}

fn sort_spans(image: &mut [Pixel], width: usize, spans: &[Span], settings: SortSettings) {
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
            image[range].sort_unstable_by_key(|pixel| std::cmp::Reverse(sort_key(pixel)));
        } else {
            image[range].sort_unstable_by_key(sort_key);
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
            return 0;
        }

        60_000 * u32::from(c_max - c_min) / u32::from(c_max)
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
