//! Minimal 16-bit PCM WAV writer used by the receiver's `record_wav` debug option.

use crate::protocol::{CHANNELS, SAMPLE_RATE};
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

pub struct WavWriter {
    file: File,
    data_len: u32,
}

impl WavWriter {
    pub fn create(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut file = File::create(path)?;
        write_header(&mut file, 0)?;
        Ok(Self { file, data_len: 0 })
    }

    pub fn write_samples(&mut self, pcm: &[i16]) -> io::Result<()> {
        let mut bytes = Vec::with_capacity(pcm.len() * 2);
        for s in pcm {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        self.file.write_all(&bytes)?;
        self.data_len = self.data_len.saturating_add(bytes.len() as u32);
        Ok(())
    }

    fn finalize(&mut self) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        write_header(&mut self.file, self.data_len)?;
        self.file.flush()?;
        Ok(())
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        let _ = self.finalize();
    }
}

fn write_header(file: &mut File, data_len: u32) -> io::Result<()> {
    let channels = CHANNELS as u32;
    let rate = SAMPLE_RATE;
    let bits = 16u32;
    let block_align = channels * bits / 8;
    let byte_rate = rate * block_align;
    let riff_size = 36u32.saturating_add(data_len);

    file.write_all(b"RIFF")?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?; // PCM
    file.write_all(&(channels as u16).to_le_bytes())?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&(block_align as u16).to_le_bytes())?;
    file.write_all(&(bits as u16).to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_len.to_le_bytes())?;
    Ok(())
}
