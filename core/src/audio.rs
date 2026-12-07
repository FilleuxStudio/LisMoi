//! Audio : assemblage des segments, export WAV/MP3, lecture de fichiers de référence, format .npy.

use anyhow::{anyhow, bail, Context, Result};
use std::io::{Cursor, Write};
use std::path::Path;

/// Fréquence d'échantillonnage du moteur ZONOS3 (mono).
pub const SAMPLE_RATE: u32 = 44_100;

/// Applique un fondu très court au début et à la fin pour éviter les « clics » entre deux segments.
pub fn fade_edges(samples: &mut [f32], ms: u32) {
    let n = ((SAMPLE_RATE * ms) / 1000) as usize;
    let n = n.min(samples.len() / 2);
    for i in 0..n {
        let g = i as f32 / n as f32;
        samples[i] *= g;
        let j = samples.len() - 1 - i;
        samples[j] *= g;
    }
}

/// Retire le silence au début et à la fin (seuil en amplitude), en gardant une petite marge.
pub fn trim_silence(samples: &[f32], threshold: f32, margin_ms: u32) -> &[f32] {
    let margin = ((SAMPLE_RATE * margin_ms) / 1000) as usize;
    let first = samples.iter().position(|s| s.abs() > threshold);
    let last = samples.iter().rposition(|s| s.abs() > threshold);
    match (first, last) {
        (Some(a), Some(b)) => &samples[a.saturating_sub(margin)..(b + margin + 1).min(samples.len())],
        _ => &samples[0..0],
    }
}

/// Silence de `ms` millisecondes.
pub fn silence(ms: u32) -> Vec<f32> {
    vec![0.0; ((SAMPLE_RATE as u64 * ms as u64) / 1000) as usize]
}

/// Encode des échantillons flottants en WAV 16 bits mono (en mémoire).
pub fn wav_bytes(samples: &[f32]) -> Result<Vec<u8>> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SAMPLE_RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut cur = Cursor::new(Vec::with_capacity(samples.len() * 2 + 44));
    {
        let mut w = hound::WavWriter::new(&mut cur, spec)?;
        for &s in samples {
            let v = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
            w.write_sample((v * 32767.0).round() as i16)?;
        }
        w.finalize()?;
    }
    Ok(cur.into_inner())
}

/// Écrit un fichier WAV.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    std::fs::write(path, wav_bytes(samples)?).with_context(|| format!("écriture de {}", path.display()))
}

/// Écrit un fichier MP3 (mono, débit constant).
pub fn write_mp3(path: &Path, samples: &[f32], kbps: u32) -> Result<()> {
    use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, MonoPcm, Quality};
    let mut b = Builder::new().ok_or_else(|| anyhow!("encodeur MP3 indisponible"))?;
    b.set_num_channels(1).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    b.set_sample_rate(SAMPLE_RATE).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    let br = match kbps {
        0..=64 => Bitrate::Kbps64,
        65..=96 => Bitrate::Kbps96,
        97..=128 => Bitrate::Kbps128,
        129..=160 => Bitrate::Kbps160,
        _ => Bitrate::Kbps192,
    };
    b.set_brate(br).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    b.set_quality(Quality::Good).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    let mut enc = b.build().map_err(|e| anyhow!("MP3 : {e:?}"))?;
    let pcm: Vec<i16> = samples
        .iter()
        .map(|&s| ((if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 }) * 32767.0).round() as i16)
        .collect();
    let mut out: Vec<u8> = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(pcm.len()));
    let n = enc.encode(MonoPcm(&pcm), out.spare_capacity_mut()).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    unsafe { out.set_len(out.len() + n) };
    out.reserve(7200);
    let n = enc.flush::<FlushNoGap>(out.spare_capacity_mut()).map_err(|e| anyhow!("MP3 : {e:?}"))?;
    unsafe { out.set_len(out.len() + n) };
    std::fs::write(path, out).with_context(|| format!("écriture de {}", path.display()))
}

/// Interprète la réponse PCM brute du moteur (float32 little-endian).
pub fn pcm_f32le(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// Décode un fichier audio (mp3, wav, flac, ogg/vorbis, m4a/aac…) en mono 44,1 kHz.
pub fn decode_file_mono(path: &Path) -> Result<Vec<f32>> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error as SymErr;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .context("format audio non reconnu (essayez un fichier WAV ou MP3)")?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow!("aucune piste audio dans le fichier"))?;
    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.ok_or_else(|| anyhow!("fréquence d'échantillonnage inconnue"))?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("codec audio non pris en charge (essayez un fichier WAV ou MP3)")?;

    let mut mono: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymErr::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymErr::ResetRequired) => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymErr::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        let ch = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        for frame in buf.samples().chunks(ch) {
            mono.push(frame.iter().sum::<f32>() / ch as f32);
        }
        if mono.len() > src_rate as usize * 300 {
            break; // 5 minutes suffisent largement pour une voix de référence
        }
    }
    if mono.is_empty() {
        bail!("le fichier audio ne contient aucun échantillon");
    }
    Ok(resample_linear(&mono, src_rate, SAMPLE_RATE))
}

/// Rééchantillonnage linéaire (suffisant pour extraire l'empreinte d'une voix).
pub fn resample_linear(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n_out = ((input.len() as f64) / ratio).round() as usize;
    (0..n_out)
        .map(|i| {
            let pos = i as f64 * ratio;
            let k = pos.floor() as usize;
            let frac = (pos - k as f64) as f32;
            let a = input[k.min(input.len() - 1)];
            let b = input[(k + 1).min(input.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Écrit un tableau float32 1D au format NumPy .npy (version 1.0).
pub fn npy_f32_bytes(data: &[f32]) -> Vec<u8> {
    let header = format!("{{'descr': '<f4', 'fortran_order': False, 'shape': ({},), }}", data.len());
    // Préambule (10 octets) + en-tête + \n, aligné sur 64 octets.
    let total = 10 + header.len() + 1;
    let pad = (64 - total % 64) % 64;
    let mut out = Vec::with_capacity(total + pad + data.len() * 4);
    out.extend_from_slice(b"\x93NUMPY\x01\x00");
    let hlen = (header.len() + pad + 1) as u16;
    out.extend_from_slice(&hlen.to_le_bytes());
    out.extend_from_slice(header.as_bytes());
    out.extend(std::iter::repeat_n(b' ', pad));
    out.push(b'\n');
    for v in data {
        out.write_all(&v.to_le_bytes()).unwrap();
    }
    out
}

/// Lit un tableau float32 .npy (1D, ou 2D aplati).
pub fn read_npy_f32(bytes: &[u8]) -> Result<Vec<f32>> {
    if bytes.len() < 10 || &bytes[..6] != b"\x93NUMPY" {
        bail!("fichier .npy invalide");
    }
    let (hlen, start) = match bytes[6] {
        1 => (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10),
        _ => (u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize, 12),
    };
    let header = std::str::from_utf8(&bytes[start..start + hlen]).unwrap_or("");
    if !header.contains("<f4") {
        bail!("le fichier .npy doit contenir des float32");
    }
    Ok(pcm_f32le(&bytes[start + hlen..]))
}

/// Estimation grossière de la fréquence fondamentale médiane (Hz), utile pour les tests et l'affichage.
pub fn median_pitch_hz(samples: &[f32]) -> Option<f32> {
    let sr = SAMPLE_RATE as usize;
    let win = sr / 25; // 40 ms
    let (min_lag, max_lag) = (sr / 400, sr / 70);
    let mut pitches = Vec::new();
    let mut pos = 0;
    while pos + win + max_lag < samples.len() {
        let frame = &samples[pos..pos + win + max_lag];
        let energy: f32 = frame[..win].iter().map(|x| x * x).sum::<f32>() / win as f32;
        if energy > 1e-4 {
            let e0: f32 = frame[..win].iter().map(|x| x * x).sum();
            let rs: Vec<f32> = (min_lag..max_lag)
                .map(|lag| {
                    let mut num = 0f32;
                    let mut el = 0f32;
                    for i in 0..win {
                        num += frame[i] * frame[i + lag];
                        el += frame[i + lag] * frame[i + lag];
                    }
                    num / (e0 * el).sqrt().max(1e-9)
                })
                .collect();
            let max = rs.iter().cloned().fold(0f32, f32::max);
            // Premier pic proche du maximum : évite de prendre l'octave inférieure.
            let pick = (1..rs.len().saturating_sub(1)).find(|&k| rs[k] >= 0.9 * max && rs[k] >= rs[k - 1] && rs[k] >= rs[k + 1]);
            if let (Some(k), true) = (pick, max > 0.6) {
                pitches.push(sr as f32 / (min_lag + k) as f32);
            }
        }
        pos += win / 2;
    }
    if pitches.is_empty() {
        return None;
    }
    pitches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(pitches[pitches.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npy_roundtrip() {
        let v = vec![0.5f32, -1.25, 3.0];
        let b = npy_f32_bytes(&v);
        assert_eq!((b.len() - v.len() * 4) % 64, 0);
        assert_eq!(read_npy_f32(&b).unwrap(), v);
    }

    #[test]
    fn wav_and_mp3_encode() {
        let tone: Vec<f32> = (0..SAMPLE_RATE).map(|i| (i as f32 * 220.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin() * 0.3).collect();
        assert_eq!(wav_bytes(&tone).unwrap().len(), 44 + tone.len() * 2);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.mp3");
        write_mp3(&p, &tone, 128).unwrap();
        assert!(std::fs::metadata(&p).unwrap().len() > 10_000);
        let back = decode_file_mono(&p).unwrap();
        assert!(back.len() > SAMPLE_RATE as usize / 2);
        let f0 = median_pitch_hz(&tone).unwrap();
        assert!((f0 - 220.0).abs() < 5.0, "{f0}");
    }

    #[test]
    fn resample_length() {
        let v = vec![0.0f32; 48_000];
        assert_eq!(resample_linear(&v, 48_000, 44_100).len(), 44_100);
    }
}
