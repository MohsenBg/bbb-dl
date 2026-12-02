use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;

use url::Url;

use super::PresentationId;
use crate::presentation::cursor::{CursorEvent, parse_cursor};
use crate::presentation::panzooms::{PanZoomEvent, parse_pan_zoom};
use crate::presentation::slides::Slide;
use crate::presentation::tldraw::{Tldraw, parse_tldraw};

#[derive(Debug, Clone)]
pub struct PresentationAsset {
    presentation_id: PresentationId,
    version: String,
    base_url: String,
    out_dir: PathBuf,
    slides: HashMap<String, Slide>,
    pub cursor_events: Vec<CursorEvent>,
    pub pan_zoom_events: Vec<PanZoomEvent>,
    pub tldraw: Option<Tldraw>,

    pub metadata_path: Option<PathBuf>,
    pub shapes_path: Option<PathBuf>,
    pub panzooms_path: Option<PathBuf>,
    pub cursor_path: Option<PathBuf>,
    pub deskshare_path: Option<PathBuf>,
    pub webcams_path: Option<PathBuf>,
    pub tldraw_path: Option<PathBuf>,

    pub skip_if_exists: bool,
}

impl PresentationAsset {
    pub fn new(presentation_id: PresentationId, version: String, base: String) -> Self {
        let out_dir = PathBuf::from("downloads").join(presentation_id.to_string());

        Self {
            presentation_id,
            version,
            base_url: base.trim_end_matches('/').to_string(),
            out_dir,
            metadata_path: None,
            shapes_path: None,
            panzooms_path: None,
            cursor_path: None,
            deskshare_path: None,
            webcams_path: None,
            tldraw_path: None,
            cursor_events: Vec::new(),
            pan_zoom_events: Vec::new(),
            tldraw: None,
            slides: HashMap::new(),
            skip_if_exists: true,
        }
    }

    pub fn new_with_url(input: &str) -> Result<PresentationAsset, String> {
        let url = Url::parse(input).map_err(|e| format!("Invalid URL: {e}"))?;

        if !matches!(url.scheme(), "http" | "https") {
            return Err("Unsupported URL scheme".to_string());
        }

        let segments: Vec<&str> = url
            .path_segments()
            .ok_or("Invalid URL path")?
            .filter(|s| !s.is_empty())
            .collect();

        let playback_index = segments
            .windows(2)
            .position(|w| w == ["playback", "presentation"])
            .ok_or("Invalid BigBlueButton playback URL")?;

        let version = segments
            .get(playback_index + 2)
            .ok_or("Missing presentation version")?;

        let raw_id = segments
            .get(playback_index + 3)
            .ok_or("Missing presentation ID")?;

        if playback_index + 4 != segments.len() {
            return Err("Unexpected URL path segments".to_string());
        }

        let presentation_id = raw_id
            .parse::<PresentationId>()
            .map_err(|e| format!("Invalid presentation ID: {e}"))?;

        let base_path = segments[..playback_index].join("/");

        let mut base_url = url.clone();
        base_url.set_path(&format!("/{}", base_path));
        base_url.set_query(None);
        base_url.set_fragment(None);

        let base = base_url.as_str().trim_end_matches('/').to_string();

        Ok(Self::new(presentation_id, version.to_string(), base))
    }

    pub fn out_dir(&self) -> &PathBuf {
        &self.out_dir
    }

    pub fn playback_url(&self) -> String {
        format!(
            "{}/playback/presentation/{}/{}",
            self.base_url, self.version, self.presentation_id
        )
    }

    pub fn presentation_url(&self) -> String {
        format!("{}/presentation/{}", self.base_url, self.presentation_id)
    }

    pub fn metadata_url(&self) -> String {
        format!("{}/metadata.xml", self.presentation_url())
    }

    pub fn shapes_url(&self) -> String {
        format!("{}/shapes.svg", self.presentation_url())
    }

    pub fn tldraw_url(&self) -> String {
        format!("{}/tldraw.json", self.presentation_url())
    }

    pub fn panzooms_url(&self) -> String {
        format!("{}/panzooms.xml", self.presentation_url())
    }

    pub fn cursor_url(&self) -> String {
        format!("{}/cursor.xml", self.presentation_url())
    }

    pub fn deskshare_url(&self) -> String {
        format!("{}/deskshare.xml", self.presentation_url())
    }

    pub fn webcam_url(&self) -> String {
        format!("{}/video/webcams.webm", self.presentation_url())
    }

    pub fn get_ordered_slides(&self) -> Vec<&Slide> {
        let mut slides: Vec<&Slide> = self.slides.values().collect();
        slides.sort_by(|a, b| a.in_time.total_cmp(&b.in_time));
        slides
    }

    pub fn slides_mut(&mut self) -> &mut HashMap<String, Slide> {
        &mut self.slides
    }

    pub fn parse_cursor(&mut self) -> Result<(), Box<dyn Error>> {
        let path = self.cursor_path.as_ref().ok_or("Cursor file not found")?;
        self.cursor_events = parse_cursor(path)?;
        Ok(())
    }

    pub fn parse_tldraw(&mut self) -> Result<(), Box<dyn Error>> {
        let path = self
            .tldraw_path
            .as_ref()
            .filter(|path| path.exists())
            .ok_or("tldraw.json not found")?;

        self.tldraw = Some(parse_tldraw(path)?);
        Ok(())
    }

    pub fn parse_pan_zoom(&mut self) -> Result<(), Box<dyn Error>> {
        let path = self
            .panzooms_path
            .as_ref()
            .filter(|path| path.exists())
            .ok_or("tldraw.json not found")?;

        self.pan_zoom_events = parse_pan_zoom(path)?;
        Ok(())
    }
}
