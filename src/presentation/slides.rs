use std::{
    error::Error,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use quick_xml::{Reader, events::Event};
use resvg::tiny_skia::{IntSize, Pixmap};

use crate::download;

#[derive(Debug, Clone)]
pub struct Slide {
    pub id: String,
    pub href: String,
    pub in_time: f64,
    pub out_time: f64,
    pub path: Option<PathBuf>,
    pub size: Option<(u32, u32)>,
}

impl Slide {
    pub fn duration(&self) -> f64 {
        self.out_time - self.in_time
    }

    /// Deck this slide belongs to, taken from `presentation/<id>/svgs/slideN.svg`.
    pub fn presentation_id(&self) -> Option<&str> {
        self.href.split('/').nth(1)
    }

    pub fn frame_count(&self, fps: u32) -> u64 {
        (self.duration() * fps as f64).round() as u64
    }

    pub fn load_slide_png(&self) -> Result<Pixmap, Box<dyn std::error::Error>> {
        let path = self.path.as_ref().ok_or("Slide path missing")?;

        let decoder = png::Decoder::new(BufReader::new(std::fs::File::open(path)?));
        let mut reader = decoder.read_info()?;

        let mut buffer = vec![0; reader.output_buffer_size().ok_or("Invalid buffer size")?];
        let info = reader.next_frame(&mut buffer)?;

        if info.color_type != png::ColorType::Rgba {
            return Err("Unsupported PNG color type (expected RGBA)".into());
        }

        let size = IntSize::from_wh(info.width, info.height).ok_or("Invalid image dimensions")?;

        Pixmap::from_vec(buffer[..info.buffer_size()].to_vec(), size)
            .ok_or_else(|| "Invalid pixel buffer".into())
    }

    pub fn size(&self) -> Result<(u32, u32), Box<dyn Error>> {
        if let Some(size) = self.size {
            return Ok(size);
        }

        let path = self.path.as_ref().ok_or("Slide path missing")?;
        let decoder = png::Decoder::new(BufReader::new(std::fs::File::open(path)?));
        let reader = decoder.read_info()?;

        Ok((reader.info().width, reader.info().height))
    }

    pub fn convert_to_png(&mut self, skip_if_exists: bool) -> Result<(), Box<dyn Error>> {
        let svg_path = self.path.as_ref().ok_or("Slide path missing")?;
        let png_path = svg_path.with_extension("png");

        if skip_if_exists && png_path.exists() {
            self.path = Some(png_path);
            return Ok(());
        }

        let svg_data = std::fs::read(svg_path)?;
        let tree = resvg::usvg::Tree::from_data(
            &svg_data,
            &resvg::usvg::Options::default(),
            &resvg::usvg::Resolvers::default(),
        )?;

        let size = tree.size().to_int_size();

        let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
            .ok_or("Failed to create PNG pixmap")?;

        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::default(),
            &mut pixmap.as_mut(),
        );

        pixmap.save_png(&png_path)?;
        self.path = Some(png_path);

        Ok(())
    }

    pub fn download(
        &mut self,
        url: &str,
        directory: &Path,
        skip_if_exists: bool,
    ) -> Result<(), Box<dyn Error>> {
        let filename = Path::new(&self.href)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("slide.svg");

        let presentation_hash = self.href.split('/').nth(1).unwrap_or("unknown");
        let save_path = directory.join(format!("{presentation_hash}_{filename}"));

        print!("Downloading slide {} ... ", self.id);

        let bytes = download::download_to_file(url, &save_path, skip_if_exists)?;

        println!("ok, {bytes} bytes");

        self.path = Some(save_path);
        Ok(())
    }
}

pub fn parse_slides(svg_content: &str) -> Result<Vec<Slide>, String> {
    let mut reader = Reader::from_str(svg_content);
    reader.config_mut().trim_text(true);

    let mut slides = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Empty(element) | Event::Start(element))
                if element.name().as_ref() == "image" =>
            {
                let mut slide = Slide {
                    id: String::new(),
                    href: String::new(),
                    in_time: 0.0,
                    out_time: 0.0,
                    path: None,
                    size: None,
                };

                let mut is_slide = false;
                let mut declared_width = 0.0f64;
                let mut declared_height = 0.0f64;

                for attr in element.attributes().flatten() {
                    let value = attr.value.as_ref();

                    match attr.key.as_ref() {
                        "class" => is_slide = value == "slide",
                        "href" | "xlink:href" => slide.href = value.to_string(),
                        "in" => slide.in_time = value.parse().unwrap_or(0.0),
                        "out" => slide.out_time = value.parse().unwrap_or(0.0),
                        "id" => slide.id = value.to_string().to_lowercase().replace("image", ""),
                        "width" => declared_width = value.parse().unwrap_or(0.0),
                        "height" => declared_height = value.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }

                if declared_width > 0.0 && declared_height > 0.0 {
                    slide.size = Some((declared_width as u32, declared_height as u32));
                }

                if is_slide && !slide.href.is_empty() {
                    slides.push(slide);
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(error.to_string()),
            _ => {}
        }
    }

    Ok(slides)
}
