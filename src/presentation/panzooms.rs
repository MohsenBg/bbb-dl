use std::{error::Error, path::Path};

use quick_xml::{Reader, events::Event};

#[derive(Debug, Clone)]
pub struct PanZoomEvent {
    pub timestamp: f64,
    pub view_box: ViewBox,
}

#[derive(Debug, Clone)]
pub struct ViewBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewBox {
    /// The viewBox in effect at `time` (the last event at or before it).
    pub fn at(events: &[PanZoomEvent], time: f64) -> Option<&ViewBox> {
        events
            .iter()
            .take_while(|event| event.timestamp <= time)
            .last()
            .map(|event| &event.view_box)
    }
}

pub fn parse_pan_zoom(path: &Path) -> Result<Vec<PanZoomEvent>, Box<dyn Error>> {
    let content = std::fs::read_to_string(path)?;
    let mut reader = Reader::from_str(&content);
    let mut events = Vec::new();

    let mut timestamp: Option<f64> = None;
    let mut view_box: Option<ViewBox> = None;

    loop {
        match reader.read_event()? {
            Event::Start(e) if e.name().as_ref() == "event" => {
                for attr in e.attributes() {
                    let attr = attr?;

                    if attr.key.as_ref() == "timestamp" {
                        timestamp = Some(attr.value.parse()?);
                    }
                }
            }

            Event::Start(e) if e.name().as_ref() == "viewBox" => {
                let value = reader.read_text(e.name())?;

                let values: Vec<f64> = value
                    .split_whitespace()
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;

                if values.len() != 4 {
                    return Err("Invalid viewBox: expected 4 values".into());
                }

                view_box = Some(ViewBox {
                    x: values[0],
                    y: values[1],
                    width: values[2],
                    height: values[3],
                });
            }

            Event::End(e) if e.name().as_ref() == "event" => {
                if let (Some(timestamp), Some(view_box)) = (timestamp.take(), view_box.take()) {
                    events.push(PanZoomEvent {
                        timestamp,
                        view_box,
                    });
                }
            }

            Event::Eof => break,
            _ => {}
        }
    }

    Ok(events)
}
