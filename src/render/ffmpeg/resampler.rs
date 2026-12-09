use ffmpeg_next as ffmpeg;

pub struct AudioResampler {
    context: ffmpeg::software::resampling::Context,
}

impl AudioResampler {
    pub fn new(
        decoder: &ffmpeg::decoder::Audio,
        encoder: &ffmpeg::encoder::Audio,
    ) -> Result<Self, ffmpeg::Error> {
        let input_format = decoder.format();
        let input_layout = decoder.channel_layout();
        let input_rate = decoder.rate();

        let output_format = encoder.format();

        let output_layout = encoder.channel_layout();
        let output_rate = encoder.rate();

        let context = ffmpeg::software::resampling::Context::get(
            input_format,
            input_layout,
            input_rate,
            output_format,
            output_layout,
            output_rate,
        )?;

        Ok(Self { context })
    }
}
