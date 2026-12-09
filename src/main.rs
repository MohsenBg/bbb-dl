mod download;
mod presentation;
mod render;

use presentation::PresentationAsset;
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let url = parse_args()?;

    let mut asset = PresentationAsset::new_with_url(&url)?;

    println!("Playback: {}", asset.playback_url());

    asset.download_main_files()?;
    asset.download_slides()?;
    asset.parse_cursor()?;
    asset.parse_tldraw()?;
    asset.parse_pan_zoom()?;

    println!("\nAll downloads saved into: {}", asset.out_dir().display());

    let output_path = asset.out_dir().join("recording.mp4");
    let renderer = render::Renderer::default();
    let slides = asset.get_ordered_slides();

    println!(
        "\nRendering {} slides to {} ...",
        slides.len(),
        output_path.display()
    );

    let start = Instant::now();
    renderer.render(&asset, &output_path)?;
    let elapsed = start.elapsed();

    println!("Done: {}", output_path.display());
    println!("Execution time: {:.2?}", elapsed);

    Ok(())
}

fn parse_args() -> Result<String, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);

    match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--url"), Some(url), None) => Ok(url),
        _ => Err("Usage: bbb-dl --url <URL>".into()),
    }
}
