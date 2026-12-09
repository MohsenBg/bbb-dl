mod reader;
mod resampler;
mod writer;
pub use reader::AudioReader;
pub use writer::MediaWriter;
pub use writer::VideoFrame;

#[cfg(test)]
mod tests {
    use super::*;
    use ffmpeg_next as ffmpeg;
    use std::path::PathBuf;

    #[test]
    fn reader_emits_frames_with_varied_sizes() {
        let path = PathBuf::from(
            "downloads/b8693a0ae0767485e5f7c856c5e692874ac59d43-1795424962167/video/webcams.webm",
        );

        if !path.is_file() {
            eprintln!("sample webm not present, skipping");
            return;
        }

        ffmpeg::init().unwrap();

        let mut reader = AudioReader::read_audio_by_input(&path).unwrap();
        let mut samples = Vec::new();

        for _ in 0..40 {
            match reader.next_frame().unwrap() {
                Some(frame) => samples.push(frame.samples()),
                None => break,
            }
        }

        println!("first {} frame sizes: {:?}", samples.len(), samples);

        assert!(!samples.is_empty(), "no frames decoded");
        assert!(
            samples.iter().all(|&n| n > 0),
            "decoder produced empty frames"
        );
    }
}

#[cfg(test)]
mod block_tests {
    use super::*;
    use ffmpeg_next as ffmpeg;
    use std::path::PathBuf;

    #[test]
    fn blocks_are_all_frame_size() {
        let path = PathBuf::from(
            "downloads/b8693a0ae0767485e5f7c856c5e692874ac59d43-1795424962167/video/webcams.webm",
        );
        if !path.is_file() {
            eprintln!("skip");
            return;
        }

        ffmpeg::init().unwrap();
        let mut reader = AudioReader::read_audio_by_input(&path).unwrap();
        println!("decoder frame_size = {}", reader.decoder().frame_size());

        let mut sizes = Vec::new();
        for _ in 0..20 {
            match reader.next_block(1024).unwrap() {
                Some(f) => sizes.push(f.samples()),
                None => break,
            }
        }
        println!("block sizes: {:?}", sizes);
        assert!(sizes.iter().all(|&n| n == 1024), "not all 1024");
    }
}
