use clap::Parser;
use image::ImageReader;
use pixachu::{Args, SortSettings, apply_pixel_sort_filter};

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let image = ImageReader::open(&args.image)?.decode()?;

    let converted_image = apply_pixel_sort_filter(
        image,
        SortSettings {
            direction: args.sort_direction,
            by: args.sort_by,
            descending: args.sort_descending,
        },
    );

    converted_image.save(&args.out)?;
    println!("Image saved : {}", args.out.display());

    Ok(())
}
