use std::error::Error;
use std::path::Path;

use ffmpeg::codec::encoder;
use ffmpeg::format::context::Output;
use ffmpeg::software::scaling;
use ffmpeg_next as ffmpeg;
use resvg::tiny_skia::Pixmap;

pub type VideoFrame = ffmpeg::frame::Video;

// MediaWriter
pub struct MediaWriter {
    octx: Output,
    pub video: VideoWriter,
    pub audio: AudioWriter,
}

// VideoWriter
pub struct VideoWriter {
    encoder: encoder::Video,
    scaler: scaling::Context,

    encoder_tb: ffmpeg::Rational,
    stream_tb: ffmpeg::Rational,

    stream_index: usize,

    width: u32,
    height: u32,

    pts: i64,
}

// AudioWriter
pub struct AudioWriter {
    encoder: encoder::Audio,

    encoder_tb: ffmpeg::Rational,
    stream_tb: ffmpeg::Rational,

    stream_index: usize,

    frame_size: u32,
    pts: i64,
}

// MediaWriter implementation
impl MediaWriter {
    pub fn create(
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        video_bit_rate: usize,
        sample_rate: usize,
        audio_bit_rate: usize,
    ) -> Result<Self, Box<dyn Error>> {
        ffmpeg::init()?;

        let mut octx = ffmpeg::format::output(path)?;

        // Create both streams before writing the header.
        let video = VideoWriter::create(&mut octx, width, height, fps, video_bit_rate)?;
        let audio = AudioWriter::create(&mut octx, sample_rate, audio_bit_rate)?;

        // Write the container header exactly once.
        octx.write_header()?;

        // The muxer may change stream time bases during header writing.
        let video_stream_tb = octx
            .stream(video.stream_index)
            .ok_or("missing video stream")?
            .time_base();

        let audio_stream_tb = octx
            .stream(audio.stream_index)
            .ok_or("missing audio stream")?
            .time_base();

        let mut video = video;
        let mut audio = audio;

        video.stream_tb = video_stream_tb;
        audio.stream_tb = audio_stream_tb;

        Ok(Self { octx, video, audio })
    }

    pub fn audio_frame_size(&self) -> u32 {
        self.audio.frame_size
    }

    pub fn write_video_frame(&mut self, frame: &mut VideoFrame) -> Result<(), Box<dyn Error>> {
        self.video.send_frame(frame)?;
        self.drain_video()?;

        Ok(())
    }

    pub fn write_audio_frame(
        &mut self,
        frame: &mut ffmpeg::frame::Audio,
    ) -> Result<(), Box<dyn Error>> {
        self.audio.send_frame(frame)?;
        self.drain_audio()?;

        Ok(())
    }

    fn drain_video(&mut self) -> Result<(), Box<dyn Error>> {
        let mut packet = ffmpeg::Packet::empty();

        while self.video.encoder.receive_packet(&mut packet).is_ok() {
            packet.rescale_ts(self.video.encoder_tb, self.video.stream_tb);

            packet.set_stream(self.video.stream_index);
            packet.write_interleaved(&mut self.octx)?;
        }

        Ok(())
    }

    fn drain_audio(&mut self) -> Result<(), Box<dyn Error>> {
        let mut packet = ffmpeg::Packet::empty();

        while self.audio.encoder.receive_packet(&mut packet).is_ok() {
            packet.rescale_ts(self.audio.encoder_tb, self.audio.stream_tb);

            packet.set_stream(self.audio.stream_index);
            packet.write_interleaved(&mut self.octx)?;
        }

        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), Box<dyn Error>> {
        self.video.encoder.send_eof()?;
        self.drain_video()?;

        self.audio.encoder.send_eof()?;
        self.drain_audio()?;

        self.octx.write_trailer()?;

        Ok(())
    }
}

impl VideoWriter {
    pub fn create(
        octx: &mut Output,
        width: u32,
        height: u32,
        fps: u32,
        bit_rate: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let codec = ffmpeg::encoder::find_by_name("libx264")
            .or_else(|| ffmpeg::encoder::find(ffmpeg::codec::Id::H264))
            .ok_or("no H.264 encoder available")?;

        let global_header = octx
            .format()
            .flags()
            .contains(ffmpeg::format::Flags::GLOBAL_HEADER);

        let (encoder, stream_index) = {
            let mut stream = octx.add_stream(codec)?;

            let mut builder = ffmpeg::codec::context::Context::new_with_codec(codec)
                .encoder()
                .video()?;

            builder.set_width(width);
            builder.set_height(height);
            builder.set_format(ffmpeg::format::Pixel::YUV420P);
            builder.set_time_base((1, fps as i32));
            builder.set_frame_rate(Some((fps as i32, 1)));
            builder.set_bit_rate(bit_rate);

            if global_header {
                builder.set_flags(ffmpeg::codec::Flags::GLOBAL_HEADER);
            }

            let encoder = builder.open_as(codec)?;

            stream.set_parameters(&encoder);

            (encoder, stream.index())
        };

        let encoder_tb = encoder.time_base();

        let scaler = ffmpeg::software::scaling::Context::get(
            ffmpeg::format::Pixel::RGBA,
            width,
            height,
            ffmpeg::format::Pixel::YUV420P,
            width,
            height,
            ffmpeg::software::scaling::Flags::BILINEAR,
        )?;

        Ok(Self {
            encoder,
            scaler,
            encoder_tb,
            stream_tb: ffmpeg::Rational(0, 1),
            stream_index,
            width,
            height,
            pts: 0,
        })
    }

    pub fn send_frame(&mut self, frame: &mut VideoFrame) -> Result<(), ffmpeg::Error> {
        frame.set_pts(Some(self.pts));
        frame.set_kind(ffmpeg::picture::Type::None);

        self.encoder.send_frame(frame)?;

        self.pts += 1;

        Ok(())
    }

    pub fn create_frame(&mut self, pixmap: &Pixmap) -> Result<VideoFrame, ffmpeg::Error> {
        let width = self.width;
        let height = self.height;

        let mut rgba_frame = ffmpeg::frame::Video::new(ffmpeg::format::Pixel::RGBA, width, height);

        let stride = rgba_frame.stride(0);
        let row_size = width as usize * 4;
        let pixels = pixmap.data();

        for y in 0..height as usize {
            let src_start = y * row_size;
            let dst_start = y * stride;

            rgba_frame.data_mut(0)[dst_start..dst_start + row_size]
                .copy_from_slice(&pixels[src_start..src_start + row_size]);
        }

        let mut yuv_frame =
            ffmpeg::frame::Video::new(ffmpeg::format::Pixel::YUV420P, width, height);

        self.scaler.run(&rgba_frame, &mut yuv_frame)?;

        Ok(yuv_frame)
    }
}

impl AudioWriter {
    pub fn create(
        octx: &mut Output,
        sample_rate: usize,
        bit_rate: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let codec =
            ffmpeg::encoder::find(ffmpeg::codec::Id::AAC).ok_or("no AAC encoder available")?;

        let global_header = octx
            .format()
            .flags()
            .contains(ffmpeg::format::Flags::GLOBAL_HEADER);

        let (encoder, stream_index) = {
            let mut stream = octx.add_stream(codec)?;

            let mut builder = ffmpeg::codec::context::Context::new_with_codec(codec)
                .encoder()
                .audio()?;

            builder.set_rate(sample_rate as i32);

            builder.set_time_base((1, sample_rate as i32));

            builder.set_channel_layout(ffmpeg::channel_layout::ChannelLayout::STEREO);

            builder.set_format(ffmpeg::format::Sample::F32(
                ffmpeg::format::sample::Type::Planar,
            ));

            builder.set_bit_rate(bit_rate);

            if global_header {
                builder.set_flags(ffmpeg::codec::Flags::GLOBAL_HEADER);
            }

            let encoder = builder.open_as(codec)?;

            stream.set_parameters(&encoder);

            (encoder, stream.index())
        };

        let frame_size = encoder.frame_size();
        let encoder_tb = encoder.time_base();

        Ok(Self {
            encoder,
            encoder_tb,
            stream_tb: ffmpeg::Rational(0, 1),
            stream_index,
            frame_size,
            pts: 0,
        })
    }

    pub fn send_frame(&mut self, frame: &mut ffmpeg::frame::Audio) -> Result<(), ffmpeg::Error> {
        frame.set_pts(Some(self.pts));
        self.encoder.send_frame(frame)?;
        self.pts += frame.samples() as i64;
        Ok(())
    }

    pub fn frame_size(&self) -> u32 {
        self.frame_size
    }
}
