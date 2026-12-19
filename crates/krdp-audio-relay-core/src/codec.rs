//! Opus / PCM frame encoding and decoding.

use crate::config::Codec;
use crate::protocol::{FRAME_I16_SAMPLES, FRAME_SAMPLES, SAMPLE_RATE};
use anyhow::{bail, Context, Result};
use opus::{Application, Channels, Decoder, Encoder};

pub struct AudioEncoder {
    inner: EncoderImpl,
}

enum EncoderImpl {
    Opus(Encoder),
    Pcm,
}

impl AudioEncoder {
    pub fn new(codec: Codec, bitrate: u32) -> Result<Self> {
        match codec {
            Codec::Opus => {
                let mut encoder = Encoder::new(SAMPLE_RATE, Channels::Stereo, Application::LowDelay)
                    .context("创建 Opus 编码器失败")?;
                encoder
                    .set_bitrate(opus::Bitrate::Bits(bitrate as i32))
                    .context("设置 Opus 码率失败")?;
                Ok(Self {
                    inner: EncoderImpl::Opus(encoder),
                })
            }
            Codec::Pcm => Ok(Self {
                inner: EncoderImpl::Pcm,
            }),
        }
    }

    /// Encode one 10 ms stereo s16le frame (1920 bytes) into a payload.
    pub fn encode(&mut self, pcm_bytes: &[u8]) -> Result<Vec<u8>> {
        if pcm_bytes.len() != FRAME_I16_SAMPLES * 2 {
            bail!(
                "unexpected PCM frame size {} (expected {})",
                pcm_bytes.len(),
                FRAME_I16_SAMPLES * 2
            );
        }
        match &mut self.inner {
            EncoderImpl::Pcm => Ok(pcm_bytes.to_vec()),
            EncoderImpl::Opus(encoder) => {
                let mut samples = [0i16; FRAME_I16_SAMPLES];
                for (i, chunk) in pcm_bytes.chunks_exact(2).enumerate() {
                    samples[i] = i16::from_le_bytes([chunk[0], chunk[1]]);
                }
                let mut out = vec![0u8; 4000];
                let n = encoder.encode(&samples, &mut out).context("Opus 编码失败")?;
                out.truncate(n);
                Ok(out)
            }
        }
    }
}

pub struct AudioDecoder {
    inner: DecoderImpl,
}

enum DecoderImpl {
    Opus(Decoder),
    Pcm,
}

impl AudioDecoder {
    pub fn new(codec: Codec) -> Result<Self> {
        match codec {
            Codec::Opus => {
                let decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo)
                    .context("创建 Opus 解码器失败")?;
                Ok(Self {
                    inner: DecoderImpl::Opus(decoder),
                })
            }
            Codec::Pcm => Ok(Self {
                inner: DecoderImpl::Pcm,
            }),
        }
    }

    /// Decode a payload into one 10 ms interleaved stereo s16le frame (960 samples).
    pub fn decode(&mut self, payload: &[u8]) -> Result<Vec<i16>> {
        match &mut self.inner {
            DecoderImpl::Pcm => {
                if payload.len() != FRAME_I16_SAMPLES * 2 {
                    bail!(
                        "unexpected PCM payload size {} (expected {})",
                        payload.len(),
                        FRAME_I16_SAMPLES * 2
                    );
                }
                let mut out = vec![0i16; FRAME_I16_SAMPLES];
                for (i, chunk) in payload.chunks_exact(2).enumerate() {
                    out[i] = i16::from_le_bytes([chunk[0], chunk[1]]);
                }
                Ok(out)
            }
            DecoderImpl::Opus(decoder) => {
                let mut out = vec![0i16; FRAME_I16_SAMPLES];
                let n = decoder
                    .decode(payload, &mut out, false)
                    .context("Opus 解码失败")?;
                if n <= 0 {
                    bail!("Opus 解码返回 0 个样本");
                }
                // `opus_decode` returns samples per channel.
                out.truncate((n as usize * 2).min(FRAME_I16_SAMPLES));
                if out.len() < FRAME_I16_SAMPLES {
                    out.resize(FRAME_I16_SAMPLES, 0);
                }
                debug_assert_eq!(n as usize, FRAME_SAMPLES);
                Ok(out)
            }
        }
    }
}
