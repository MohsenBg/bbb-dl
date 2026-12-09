use std::error::Error;
use std::path::Path;

use super::ffmpeg::MediaWriter;
use crate::presentation::PresentationAsset;
use crate::presentation::cursor::CursorEvent;
use crate::presentation::tldraw::Shape;
use crate::render::Composer;
use crate::render::ffmpeg::{AudioReader, VideoFrame};
use crate::render::geometry::FrameTransform;

pub struct Renderer {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bit_rate: usize,
    pub sample_rate: usize,
    pub audio_bit_rate: usize,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            width: 1440,
            height: 1080,
            fps: 30,
            video_bit_rate: 5_000_000,
            sample_rate: 48000,
            audio_bit_rate: 128_000,
        }
    }
}

impl Renderer {
    pub fn render(&self, asset: &PresentationAsset, output: &Path) -> Result<(), Box<dyn Error>> {
        let mut writer = MediaWriter::create(
            output,
            self.width,
            self.height,
            self.fps,
            self.video_bit_rate,
            self.sample_rate,
            self.audio_bit_rate,
        )?;

        let slides: Vec<_> = asset.get_ordered_slides().into_iter().take(6).collect();
        let cursors = asset.cursor_events.as_slice();
        let panzooms = asset.pan_zoom_events.as_slice();
        let mut next_cursor_index = 0;
        let mut current_cursor = CursorEvent::empty();
        let composer = Composer::new(8.0);
        let mut audio = AudioReader::read_audio_by_input(
            asset.webcams_path.as_ref().ok_or("webcams missing")?,
        )?;
        let frame_size = writer.audio_frame_size() as usize;
        let mut audio_time = 0.0f64;

        for slide in slides {
            let frames = slide.frame_count(self.fps);
            let slide_size = slide.size.ok_or("Slide size missing")?;
            let strokes = asset
                .tldraw
                .as_ref()
                .map_or(&[][..], |tldraw| tldraw.strokes(&slide.id));

            if frames == 0 {
                continue;
            }

            // Load and resize the slide only once.
            let base_image =
                composer.resize_canvas(&slide.load_slide_png()?, self.width, self.height)?;

            let mut last_frame: Option<VideoFrame> = None;
            let mut panzoom_index = 0;
            let mut transform = FrameTransform::new(
                (slide_size.0 as f64, slide_size.1 as f64),
                &panzooms[0].view_box,
                (self.width, self.height),
            );
            let mut dirty = false;
            let mut previous_time = slide.in_time;

            for i in 0..frames {
                let current_time = slide.in_time + i as f64 / self.fps as f64;

                while audio_time <= current_time {
                    match audio.next_block(frame_size)? {
                        Some(mut block) => {
                            writer.write_audio_frame(&mut block)?;
                            audio_time += frame_size as f64 / self.sample_rate as f64;
                        }
                        None => break, // source exhausted -> silent tail, as you chose
                    }
                }

                // Rebuild the transform when the panzoom viewBox changes.
                let mut advanced = false;
                while panzoom_index + 1 < panzooms.len()
                    && panzooms[panzoom_index + 1].timestamp <= current_time
                {
                    panzoom_index += 1;
                    advanced = true;
                }

                if advanced {
                    transform = FrameTransform::new(
                        (slide_size.0 as f64, slide_size.1 as f64),
                        &panzooms[panzoom_index].view_box,
                        (self.width, self.height),
                    );
                    dirty = true;
                }

                // Apply all cursor events up to the current timestamp.
                while next_cursor_index < cursors.len()
                    && cursors[next_cursor_index].timestamp <= current_time
                {
                    dirty = true;
                    current_cursor = cursors[next_cursor_index].clone();
                    next_cursor_index += 1;
                }

                // A stroke appearing or vanishing also invalidates the frame.
                if !dirty && strokes_changed(strokes, previous_time, current_time) {
                    dirty = true;
                }

                if !dirty && let Some(frame) = last_frame.as_mut() {
                    writer.write_video_frame(frame)?;
                    continue;
                }

                // Start with a clean slide image every frame.
                let mut image = base_image.clone();

                composer.draw_strokes(&mut image, strokes, current_time, &transform);

                if current_cursor.is_visible() {
                    composer.draw_cursor(&mut image, &current_cursor, &transform);
                }

                let frame = writer.video.create_frame(&image)?;
                let mut frame = frame;
                writer.write_video_frame(&mut frame)?;

                last_frame = Some(frame);
                dirty = false;
                previous_time = current_time;
            }
        }

        writer.finish()
    }
}

/// Did any stroke appear or vanish in `(from, to]`?
fn strokes_changed(strokes: &[Shape], from: f64, to: f64) -> bool {
    strokes.iter().any(|shape| {
        let appeared = from < shape.timestamp && shape.timestamp <= to;
        let vanished = shape.undo.is_some_and(|undo| from < undo && undo <= to);

        appeared || vanished
    })
}
