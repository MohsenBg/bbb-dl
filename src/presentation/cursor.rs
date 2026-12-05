use core::fmt;
use std::{error::Error, path::PathBuf};

use quick_xml::{Reader, events::Event};

#[derive(Debug, Clone)]
pub struct CursorEvent {
    pub timestamp: f64,
    pub x: f64,
    pub y: f64,
}

impl CursorEvent {
    pub fn is_visible(&self) -> bool {
        self.x > 0.0 && self.y > 0.0
    }
    pub fn empty() -> Self {
        CursorEvent {
            timestamp: 0.0,
            x: -1.0,
            y: -1.0,
        }
    }
}

impl fmt::Display for CursorEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CursorEvent(timestamp: {}, x: {}, y: {})",
            self.timestamp, self.x, self.y
        )
    }
}

pub fn parse_cursor(path: &PathBuf) -> Result<Vec<CursorEvent>, Box<dyn Error>> {
    let mut reader = Reader::from_file(path)?;
    reader.config_mut().trim_text(true);

    let mut events = Vec::new();
    let mut current_timestamp: Option<f64> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(e) if e.name().as_ref() == "event" => {
                for attr in e.attributes() {
                    let attr = attr?;

                    if attr.key.as_ref() == "timestamp" {
                        current_timestamp = Some(attr.value.as_ref().parse()?);
                    }
                }
            }

            Event::Text(e) => {
                if let Some(coords) = e.trim().split_once(' ') {
                    let x: f64 = coords.0.parse()?;
                    let y: f64 = coords.1.trim().parse()?;

                    if let Some(timestamp) = current_timestamp {
                        events.push(CursorEvent { timestamp, x, y });
                    }
                }
            }

            Event::End(e) if e.name().as_ref() == "event" => {
                current_timestamp = None;
            }

            Event::Eof => break,
            _ => {}
        }
    }

    Ok(events)
}
