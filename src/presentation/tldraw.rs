use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct Tldraw {
    pub version: String,
    pub slides: HashMap<String, Vec<Shape>>,
}

#[derive(Debug, Clone)]
pub struct Shape {
    pub id: String,
    pub timestamp: f64,
    pub undo: Option<f64>,
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    pub index: String,
    pub kind: ShapeKind,
    pub draw: Option<DrawData>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeKind {
    Draw,
    Geo,
    Note,
    Other(String),
}

#[derive(Debug, Clone)]
pub struct DrawData {
    pub color: String,
    pub size: String,
    pub segments: Vec<Vec<Point>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Tldraw {
    pub fn strokes(&self, slide_id: &str) -> &[Shape] {
        self.slides.get(slide_id).map_or(&[], Vec::as_slice)
    }
}

#[derive(Deserialize)]
struct RawFile {
    #[serde(default)]
    bbb_version: String,
    #[serde(flatten)]
    pages: HashMap<String, RawPage>,
}

#[derive(Deserialize)]
struct RawPage {
    #[serde(default)]
    timestamp: f64,
    #[serde(default)]
    shapes: Vec<RawShape>,
}

#[derive(Deserialize)]
struct RawShape {
    #[serde(default)]
    timestamp: f64,
    undo: Option<f64>,

    opacity: Option<f64>,

    #[serde(default)]
    shape_data: RawShapeData,
}

#[derive(Deserialize, Default)]
struct RawShapeData {
    #[serde(default)]
    id: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    index: String,
    #[serde(default)]
    meta: RawMeta,
    #[serde(default)]
    props: serde_json::Value,
}

#[derive(Deserialize, Default)]
struct RawMeta {
    #[serde(rename = "presentationId", default)]
    presentation_id: String,
}

pub fn parse_tldraw(path: &Path) -> Result<Tldraw, Box<dyn Error>> {
    let content = std::fs::read_to_string(path)?;
    let file: RawFile = serde_json::from_str(&content)?;

    // new: one entry per bucket, nothing merged, nothing sorted
    let mut slides = HashMap::with_capacity(file.pages.len());

    for (key, page) in file.pages {
        let strokes = page
            .shapes
            .iter()
            .filter(|raw| !raw.shape_data.id.is_empty())
            .map(|raw| Shape {
                id: raw.shape_data.id.clone(),
                timestamp: raw.timestamp,
                undo: raw.undo.filter(|undo| *undo >= 0.0),
                x: raw.shape_data.x,
                y: raw.shape_data.y,
                opacity: raw.opacity.unwrap_or(1.0),
                index: raw.shape_data.index.clone(),
                kind: ShapeKind::from_type(&raw.shape_data.kind),
                draw: parse_draw(&raw.shape_data.kind, &raw.shape_data.props),
            })
            .collect();

        slides.insert(key, strokes);
    }

    Ok(Tldraw {
        version: file.bbb_version,
        slides,
    })
}

impl ShapeKind {
    fn from_type(kind: &str) -> Self {
        match kind {
            "draw" => Self::Draw,
            "geo" => Self::Geo,
            "note" => Self::Note,
            other => Self::Other(other.to_string()),
        }
    }
}

fn parse_draw(kind: &str, props: &serde_json::Value) -> Option<DrawData> {
    if kind != "draw" {
        return None;
    }

    let segments = props
        .get("segments")
        .and_then(|segments| segments.as_array())
        .map(|segments| {
            segments
                .iter()
                .filter_map(|segment| {
                    let points = segment.get("points")?.as_array()?;

                    Some(
                        points
                            .iter()
                            .map(|point| Point {
                                x: point.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                                y: point.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                                z: point.get("z").and_then(|v| v.as_f64()).unwrap_or(0.5),
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .filter(|points: &Vec<Point>| points.len() >= 2)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Some(DrawData {
        color: props
            .get("color")
            .and_then(|v| v.as_str())
            .unwrap_or("black")
            .to_string(),
        size: props
            .get("size")
            .and_then(|v| v.as_str())
            .unwrap_or("m")
            .to_string(),
        segments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample() -> Option<Tldraw> {
        let path = PathBuf::from(
            "downloads/b8693a0ae0767485e5f7c856c5e692874ac59d43-1795424962167/tldraw.json",
        );

        if !path.is_file() {
            eprintln!("sample tldraw.json not present, skipping");
            return None;
        }

        Some(parse_tldraw(&path).unwrap())
    }

    #[test]
    fn buckets_match_the_recording() {
        let Some(tldraw) = sample() else { return };

        assert_eq!(tldraw.slides.len(), 34, "expected 34 buckets");

        // Counts taken from the raw file.
        assert_eq!(tldraw.strokes("4").len(), 6);
        assert_eq!(tldraw.strokes("9").len(), 13);
        assert_eq!(tldraw.strokes("23").len(), 108);
        assert_eq!(tldraw.strokes("35").len(), 374);
        assert_eq!(tldraw.strokes("64").len(), 1);
    }

    #[test]
    fn missing_bucket_is_empty() {
        let Some(tldraw) = sample() else { return };

        assert!(tldraw.strokes("1").is_empty());
        assert!(tldraw.strokes("66").is_empty());
    }

    #[test]
    fn buckets_do_not_repeat_shape_ids() {
        let Some(tldraw) = sample() else { return };

        for (key, strokes) in &tldraw.slides {
            let unique: std::collections::HashSet<&str> =
                strokes.iter().map(|shape| shape.id.as_str()).collect();

            assert_eq!(unique.len(), strokes.len(), "duplicate ids in bucket {key}");
        }
    }

    #[test]
    fn undo_sentinel_becomes_none() {
        let Some(tldraw) = sample() else { return };

        let strokes = tldraw.strokes("35");
        assert!(strokes.iter().any(|shape| shape.undo.is_none()));
        assert!(strokes.iter().any(|shape| shape.undo.is_some()));
    }

    #[test]
    fn every_bucket_key_matches_a_slide_id() {
        let Some(tldraw) = sample() else { return };

        let svg_path = PathBuf::from(
            "downloads/b8693a0ae0767485e5f7c856c5e692874ac59d43-1795424962167/shapes.svg",
        );

        if !svg_path.is_file() {
            eprintln!("sample shapes.svg not present, skipping");
            return;
        }

        let svg = std::fs::read_to_string(svg_path).unwrap();
        let slides = crate::presentation::slides::parse_slides(&svg).unwrap();

        // Slide ids are already stripped of the "image" prefix by parse_slides.
        let slide_ids: std::collections::HashSet<&str> =
            slides.iter().map(|slide| slide.id.as_str()).collect();

        for key in tldraw.slides.keys() {
            assert!(
                slide_ids.contains(key.as_str()),
                "bucket {key} has no matching slide image"
            );
        }

        // 66 slides, 34 with drawing.
        assert_eq!(slides.len(), 66);
        assert_eq!(tldraw.slides.len(), 34);
    }
}
