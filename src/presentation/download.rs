use crate::presentation::slides;
use crate::{download, presentation::PresentationAsset};
use std::error::Error;
use std::fs;

impl PresentationAsset {
    pub fn download_main_files(&mut self) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(self.out_dir())?;

        let files = [
            ("metadata.xml", self.metadata_url()),
            ("shapes.svg", self.shapes_url()),
            ("tldraw.json", self.tldraw_url()),
            ("panzooms.xml", self.panzooms_url()),
            ("cursor.xml", self.cursor_url()),
            ("deskshare.xml", self.deskshare_url()),
            ("video/webcams.webm", self.webcam_url()),
        ];

        for (name, url) in files {
            let path = self.out_dir().join(name);

            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }

            print!("Downloading {name} ... ");

            match download::download_to_file(&url, &path, self.skip_if_exists) {
                Ok(bytes) => {
                    println!("ok, {bytes} bytes");

                    match name {
                        "metadata.xml" => self.metadata_path = Some(path),
                        "shapes.svg" => self.shapes_path = Some(path),
                        "tldraw.json" => self.tldraw_path = Some(path),
                        "panzooms.xml" => self.panzooms_path = Some(path),
                        "cursor.xml" => self.cursor_path = Some(path),
                        "deskshare.xml" => self.deskshare_path = Some(path),
                        "video/webcams.webm" => self.webcams_path = Some(path),
                        _ => unreachable!(),
                    }
                }
                Err(e) => {
                    println!("failed: {e}");
                }
            }
        }

        Ok(())
    }

    pub fn download_slides(&mut self) -> Result<(), Box<dyn Error>> {
        let shapes_path = self
            .shapes_path
            .as_ref()
            .filter(|path| path.exists())
            .ok_or("shapes.svg not found")?;

        println!("\nParsing shapes.svg for slides...");

        let svg_content = std::fs::read_to_string(shapes_path)?;
        let slides = slides::parse_slides(&svg_content)?;

        println!("Found {} slides!\n", slides.len());

        let slide_dir = self.out_dir().join("slides");
        std::fs::create_dir_all(&slide_dir)?;

        for mut slide in slides {
            let url = format!("{}/{}", self.presentation_url(), slide.href);

            std::fs::create_dir_all(&slide_dir)?;
            let id = slide.id.clone();
            slide.download(&url, &slide_dir, self.skip_if_exists)?;
            slide.convert_to_png(self.skip_if_exists)?;

            self.slides_mut().insert(id, slide);
        }
        Ok(())
    }
}
