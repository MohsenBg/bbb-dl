use std::path::Path;

use ffmpeg_next::{self as ffmpeg, error::EAGAIN, frame};

pub struct AudioReader {
    pending: Vec<Vec<f32>>,
    input: ffmpeg::format::context::Input, // ← the open container
    decoder: ffmpeg::decoder::Audio,
    audio_stream_index: usize,
    eof: bool,
}

impl AudioReader {
    pub fn read_audio_by_input(path: &Path) -> Result<Self, ffmpeg::Error> {
        let input = ffmpeg::format::input(path)?;

        let audio_stream = input
            .streams()
            .best(ffmpeg::media::Type::Audio)
            .ok_or(ffmpeg::Error::StreamNotFound)?;

        let audio_stream_index = audio_stream.index();
        let context = ffmpeg::codec::context::Context::from_parameters(audio_stream.parameters())?;
        let decoder = context.decoder().audio()?;
        let pending = vec![Vec::new(); decoder.channel_layout().channels() as usize];

        Ok(Self {
            input,
            audio_stream_index,
            decoder,
            pending,
            eof: false,
        })
    }

    pub fn decoder(&self) -> &ffmpeg::decoder::Audio {
        &self.decoder
    }

    pub fn next_frame(&mut self) -> Result<Option<frame::Audio>, ffmpeg::Error> {
        let mut frame = ffmpeg::frame::Audio::empty();

        loop {
            // try to pull a decoded frame first
            match self.decoder.receive_frame(&mut frame) {
                Ok(()) => return Ok(Some(frame)),
                Err(ffmpeg::Error::Other { errno }) if errno == EAGAIN => { /* need more input */ }
                Err(ffmpeg::Error::Eof) => return Ok(None),
                Err(e) => return Err(e),
            }

            //  not ready -> send the next packet
            if self.eof {
                return Ok(None);
            }

            let mut sent = false;
            for (stream, packet) in self.input.packets() {
                if stream.index() == self.audio_stream_index {
                    self.decoder.send_packet(&packet)?;
                    sent = true;
                    break;
                }
            }

            // no packet left -> flush and drain
            if !sent {
                self.decoder.send_eof()?;
                self.eof = true;
            }
        }
    }

    pub fn next_block(&mut self, frame_size: usize) -> Result<Option<frame::Audio>, ffmpeg::Error> {
        loop {
            if self.pending[0].len() >= frame_size {
                return Ok(Some(self.take_block(frame_size)));
            }

            match self.next_frame()? {
                Some(frame) => self.append(&frame),
                None => {
                    if self.pending[0].is_empty() {
                        return Ok(None);
                    }
                    while self.pending[0].len() < frame_size {
                        for ch in &mut self.pending {
                            ch.push(0.0);
                        }
                    }
                    return Ok(Some(self.take_block(frame_size)));
                }
            }
        }
    }

    fn take_block(&mut self, frame_size: usize) -> ffmpeg::frame::Audio {
        let mut out = ffmpeg::frame::Audio::new(
            ffmpeg::format::Sample::F32(ffmpeg::format::sample::Type::Planar),
            frame_size,
            self.decoder.channel_layout(),
        );

        for (i, channel) in self.pending.iter_mut().enumerate() {
            out.plane_mut::<f32>(i)
                .copy_from_slice(&channel[..frame_size]);
            channel.drain(..frame_size);
        }

        out
    }

    fn append(&mut self, frame: &ffmpeg::frame::Audio) {
        for (i, channel) in self.pending.iter_mut().enumerate() {
            channel.extend_from_slice(frame.plane::<f32>(i));
        }
    }
}
