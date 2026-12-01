//! Durable narration is MPEG-2 Layer III, 24 kHz mono at 64 kb/s. LAME writes
//! its gapless sample counts to a seekable first frame, including for stdin.
use super::chapter_audio::{scratch, AudioMetadata};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid narration MP3")
}

pub(super) fn inspect(file: &mut File) -> io::Result<AudioMetadata> {
    // This is the fixed encoding profile produced below. The Info frame records
    // the frame count and file length, followed by the LAME delay/padding tag.
    let mut h = [0; 192];
    file.read_exact(&mut h)?;
    if h[..4] != [0xff, 0xf3, 0x84, 0xc4]
        || &h[13..17] != b"Info"
        || h[17..21] != [0, 0, 0, 15]
        || &h[133..137] != b"LAME"
    {
        return Err(invalid());
    }
    let frames = u32::from_be_bytes(h[21..25].try_into().unwrap()) as u64;
    let bytes = u32::from_be_bytes(h[25..29].try_into().unwrap()) as u64;
    if file.metadata()?.len() != bytes || bytes != (frames + 1) * 192 {
        return Err(invalid());
    }
    let delay = (u64::from(h[154]) << 4) | u64::from(h[155] >> 4);
    let padding = (u64::from(h[155] & 15) << 8) | u64::from(h[156]);
    let samples = (frames * 576)
        .checked_sub(delay + padding)
        .filter(|n| *n > 0)
        .ok_or_else(invalid)?;
    Ok(AudioMetadata {
        bytes,
        pcm_bytes: samples * 2,
        samples,
    })
}

fn encode(
    destination: &Path,
    samples: u64,
    write: impl FnOnce(&mut std::process::ChildStdin) -> io::Result<()>,
) -> io::Result<AudioMetadata> {
    let (temporary, file) = scratch(destination)?;
    drop(file);
    let mut encoder = Command::new("lame")
        .args([
            "--silent",
            "--noreplaygain",
            "-r",
            "-s",
            "24",
            "--bitwidth",
            "16",
            "--signed",
            "--little-endian",
            "-m",
            "m",
            "-b",
            "64",
            "-",
        ])
        .arg(&temporary.0)
        .stdin(Stdio::piped())
        .spawn()?;
    let written = write(&mut encoder.stdin.take().unwrap());
    let status = encoder.wait()?;
    written?;
    if !status.success() {
        return Err(invalid());
    }
    let mut file = File::open(&temporary.0)?;
    let info = inspect(&mut file)?;
    if info.samples != samples {
        return Err(invalid());
    }
    file.sync_all()?;
    fs::rename(&temporary.0, destination)?;
    File::open(destination.parent().unwrap())?.sync_all()?;
    Ok(info)
}

/// Older job caches may still contain a verified WAV. Recover its audio before a
/// missing MP3 could be interpreted as a request to pay for synthesis again.
pub(super) fn import_wav(source: &Path, destination: &Path) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let info = super::chapter_audio::inspect_part(source)?;
    let mut file = File::open(source)?;
    file.seek(SeekFrom::Start(44))?;
    encode(destination, info.samples, |input| {
        if io::copy(&mut file, input)? != info.pcm_bytes {
            return Err(invalid());
        }
        Ok(())
    })
    .map(|_| ())
}

pub(super) fn save_unit(destination: &Path, pcm: &[u8]) -> io::Result<()> {
    encode(destination, pcm.len() as u64 / 2, |input| {
        input.write_all(pcm)
    })
    .map(|_| ())
}

pub(super) fn assemble(
    parts: &[PathBuf],
    destination: &Path,
    samples: u64,
    cancelled: impl Fn() -> bool,
) -> io::Result<AudioMetadata> {
    encode(destination, samples, |input| {
        for part in parts {
            if cancelled() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Chapter cancelled",
                ));
            }
            let mut decoder = Command::new("lame")
                .args(["--silent", "--decode", "-t"])
                .arg(part)
                .arg("-")
                .stdout(Stdio::piped())
                .spawn()?;
            let copied = io::copy(&mut decoder.stdout.take().unwrap(), input);
            let status = decoder.wait()?;
            copied?;
            if !status.success() {
                return Err(invalid());
            }
        }
        if cancelled() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Chapter cancelled",
            ));
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mp3_cache_preserves_sample_counts_through_assembly_and_detects_truncation() {
        if Command::new("lame").arg("--version").output().is_err() {
            assert!(std::env::var_os("CROSS_CANON_REQUIRE_MP3_ENCODER").is_none());
            return;
        }
        let dir = std::env::temp_dir().join(format!("cc-mp3-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp3");
        let b = dir.join("b.mp3");
        let out = dir.join("chapter.mp3");
        save_unit(&a, &vec![0; 2 * 53111]).unwrap();
        save_unit(&b, &vec![0; 2 * 21679]).unwrap();
        let info = assemble(&[a, b], &out, 74790, || false).unwrap();
        assert_eq!(info.samples, 74790);
        assert!(info.bytes < info.pcm_bytes / 4);
        let decoded = Command::new("lame")
            .args(["--silent", "--decode", "-t"])
            .arg(&out)
            .arg("-")
            .output()
            .unwrap();
        assert!(decoded.status.success());
        assert_eq!(decoded.stdout.len(), 149580);
        fs::OpenOptions::new()
            .write(true)
            .open(&out)
            .unwrap()
            .set_len(info.bytes - 1)
            .unwrap();
        assert!(inspect(&mut File::open(&out).unwrap()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
