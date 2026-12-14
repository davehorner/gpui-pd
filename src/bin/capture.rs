//! Windows Graphics Capture video and output-loopback WAV helper; no microphone.
#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("Native video recording currently requires Windows 10 1903 or newer");
    std::process::exit(1);
}
#[cfg(target_os = "windows")]
fn main() {
    if let Err(error) = capture::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
#[cfg(target_os = "windows")]
mod capture {
    use cpal::{
        FromSample, Sample,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    };
    use std::{
        fs::{File, OpenOptions},
        io::{BufWriter, Read, Seek, SeekFrom, Write},
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicU64, Ordering},
            mpsc,
        },
        time::{Duration, Instant},
    };
    use windows_capture::{
        capture::{Context, GraphicsCaptureApiHandler},
        encoder::{
            AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
            VideoSettingsSubType,
        },
        frame::Frame,
        graphics_capture_api::InternalCaptureControl,
        settings::{
            ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
            MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
        },
        window::Window,
    };
    type Error = Box<dyn std::error::Error + Send + Sync>;
    struct Flags {
        path: PathBuf,
        fps: u32,
        epoch: Instant,
        epoch_unix:f64,
        ready: mpsc::Sender<serde_json::Value>,
    }
    struct Capture {
        flags: Flags,
        encoder: Option<VideoEncoder>,
        size: Option<(u32, u32)>,
        frames: u64,
        start: f64,
    }
    impl GraphicsCaptureApiHandler for Capture {
        type Flags = Flags;
        type Error = Error;
        fn new(ctx: Context<Flags>) -> Result<Self, Error> {
            Ok(Self {
                flags: ctx.flags,
                encoder: None,
                size: None,
                frames: 0,
                start: 0.,
            })
        }
        fn on_frame_arrived(
            &mut self,
            frame: &mut Frame,
            _: InternalCaptureControl,
        ) -> Result<(), Error> {
            let size = (frame.width(), frame.height());
            if self.encoder.is_none() {
                self.start = self.flags.epoch.elapsed().as_secs_f64();
                eprintln!(
                    "Capture frame: {}x{}; initializing Windows H.264 encoder",
                    size.0, size.1
                );
                self.encoder = Some(VideoEncoder::new(
                    VideoSettingsBuilder::new(size.0, size.1)
                        .sub_type(VideoSettingsSubType::H264)
                        .frame_rate(self.flags.fps),
                    AudioSettingsBuilder::default().disabled(true),
                    ContainerSettingsBuilder::default(),
                    &self.flags.path,
                )?);
                self.size = Some(size);
            }
            if self.size != Some(size) {
                return Err("Window resized during recording; keep its size fixed".into());
            }
            self.encoder.as_mut().unwrap().send_frame(frame)?;
            self.frames += 1;
            if self.frames == 1 {
                let _=self.flags.ready.send(serde_json::json!({"ready":true,"video_start_seconds":self.start,"video_started_unix_seconds":self.flags.epoch_unix+self.start,"width":size.0,"height":size.1,"fps":self.flags.fps}));
            }
            Ok(())
        }
    }
    struct Chunk {
        at: u64,
        samples: Vec<f32>,
    }
    fn stream<T>(
        device: &cpal::Device,
        config: &cpal::StreamConfig,
        tx: mpsc::SyncSender<Chunk>,
        epoch: Instant,
        errors: mpsc::Sender<String>,
        xruns: Arc<AtomicU64>,
    ) -> Result<cpal::Stream, cpal::Error>
    where
        T: cpal::SizedSample,
        f32: FromSample<T>,
    {
        let rate = config.sample_rate;
        let channels = config.channels as usize;
        let mut origin: Option<(cpal::StreamInstant, u64)> = None;
        device.build_input_stream(
            *config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                let timestamp = info.timestamp();
                let (first, offset) = *origin.get_or_insert_with(|| {
                    let latency = timestamp.callback.duration_since(timestamp.capture);
                    (
                        timestamp.capture,
                        (epoch.elapsed().saturating_sub(latency).as_secs_f64() * rate as f64)
                            as u64,
                    )
                });
                let at = offset
                    + (timestamp.capture.duration_since(first).as_secs_f64() * rate as f64) as u64;
                if data.len() % channels == 0 {
                    let _ = tx.try_send(Chunk {
                        at,
                        samples: data.iter().map(|&v| f32::from_sample(v)).collect(),
                    });
                }
            },
            move |e| {
                if e.kind() == cpal::ErrorKind::Xrun {
                    xruns.fetch_add(1, Ordering::Relaxed);
                } else {
                    let _ = errors.send(e.to_string());
                }
            },
            None,
        )
    }
    fn header(
        writer: &mut BufWriter<File>,
        rate: u32,
        channels: u16,
        frames: u64,
    ) -> std::io::Result<()> {
        let bytes = frames
            .checked_mul(channels as u64 * 4)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| std::io::Error::other("Audio recording exceeds WAV limit"))?;
        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(b"RIFF")?;
        writer.write_all(&(36u32 + bytes).to_le_bytes())?;
        writer.write_all(b"WAVEfmt ")?;
        writer.write_all(&16u32.to_le_bytes())?;
        writer.write_all(&3u16.to_le_bytes())?;
        writer.write_all(&channels.to_le_bytes())?;
        writer.write_all(&rate.to_le_bytes())?;
        writer.write_all(&(rate * channels as u32 * 4).to_le_bytes())?;
        writer.write_all(&(channels * 4).to_le_bytes())?;
        writer.write_all(&32u16.to_le_bytes())?;
        writer.write_all(b"data")?;
        writer.write_all(&bytes.to_le_bytes())?;
        Ok(())
    }
    fn audio(
        path: PathBuf,
        epoch: Instant,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<(), String>>,
    ) -> Result<serde_json::Value, Error> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No default output device for loopback")?;
        let supported = device.default_output_config()?;
        let config: cpal::StreamConfig = supported.clone().into();
        let rate = config.sample_rate;
        let channels = config.channels;
        let (tx, rx) = mpsc::sync_channel(128);
        let (err_tx, err_rx) = mpsc::channel();
        let xruns = Arc::new(AtomicU64::new(0));
        let input = match supported.sample_format() {
            cpal::SampleFormat::F32 => {
                stream::<f32>(&device, &config, tx, epoch, err_tx, xruns.clone())?
            }
            cpal::SampleFormat::I16 => {
                stream::<i16>(&device, &config, tx, epoch, err_tx, xruns.clone())?
            }
            cpal::SampleFormat::I32 => {
                stream::<i32>(&device, &config, tx, epoch, err_tx, xruns.clone())?
            }
            cpal::SampleFormat::U16 => {
                stream::<u16>(&device, &config, tx, epoch, err_tx, xruns.clone())?
            }
            format => return Err(format!("Unsupported output loopback format {format:?}").into()),
        };
        let mut file = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
        header(&mut file, rate, channels, 0)?;
        input.play()?;
        let _ = ready.send(Ok(()));
        let mut written = 0u64;
        let silence = vec![0u8; 4096 * channels as usize * 4];
        while !stop.load(Ordering::Relaxed) {
            if let Ok(error) = err_rx.try_recv() {
                return Err(error.into());
            }
            if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(20)) {
                while written < chunk.at {
                    let n = (chunk.at - written).min(4096);
                    file.write_all(&silence[..n as usize * channels as usize * 4])?;
                    written += n;
                }
                let frames = chunk.samples.len() / channels as usize;
                let skip = written.saturating_sub(chunk.at).min(frames as u64) as usize;
                for value in &chunk.samples[skip * channels as usize..] {
                    file.write_all(&value.to_le_bytes())?;
                }
                written += (frames - skip) as u64;
            }
        }
        drop(input);
        let end = (epoch.elapsed().as_secs_f64() * rate as f64) as u64;
        while written < end {
            let n = (end - written).min(4096);
            file.write_all(&silence[..n as usize * channels as usize * 4])?;
            written += n;
        }
        header(&mut file, rate, channels, written)?;
        file.flush()?;
        Ok(
            serde_json::json!({"frames":written,"sample_rate":rate,"channels":channels,"recoverable_xruns":xruns.load(Ordering::Relaxed)}),
        )
    }
    pub fn run() -> Result<(), Error> {
        let args: Vec<_> = std::env::args().collect();
        if args.len() != 6 {
            return Err("Usage: gpui-pd-capture PID VIDEO.mp4 AUDIO.wav FPS audio|silent".into());
        }
        let pid: u32 = args[1].parse()?;
        let path = PathBuf::from(&args[2]);
        if path.exists() {
            return Err("Video already exists".into());
        }
        let fps: u32 = args[4].parse()?;
        if !(1..=60).contains(&fps) {
            return Err("FPS must be 1..60".into());
        }
        let window = Window::enumerate()?
            .into_iter()
            .filter(|w| w.process_id().ok() == Some(pid) && w.is_valid())
            .max_by_key(|w| {
                w.rect()
                    .map(|r| (r.right - r.left) as i64 * (r.bottom - r.top) as i64)
                    .unwrap_or(0)
            })
            .ok_or("No visible editor window for this PID")?;
        let epoch = Instant::now();
        let epoch_unix=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs_f64();
        let stop = Arc::new(AtomicBool::new(false));
        let mut audio_thread = None;
        if args[5] == "audio" {
            let p = PathBuf::from(&args[3]);
            let stopped = stop.clone();
            let (tx, rx) = mpsc::channel();
            let failed = tx.clone();
            audio_thread = Some(std::thread::spawn(move || {
                let result = audio(p, epoch, stopped, tx);
                if let Err(e) = &result {
                    let _ = failed.send(Err(e.to_string()));
                }
                result.map_err(|e| e.to_string())
            }));
            rx.recv_timeout(Duration::from_secs(15))??;
        }
        let (tx, rx) = mpsc::channel();
        let flags = Flags {
            path,
            fps,
            epoch,
            epoch_unix,
            ready: tx,
        };
        let settings = Settings::new(
            window,
            CursorCaptureSettings::WithCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Exclude,
            MinimumUpdateIntervalSettings::Custom(Duration::from_secs_f64(1. / fps as f64)),
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            flags,
        );
        let control = Capture::start_free_threaded(settings)?;
        let callback = control.callback();
        let ready = rx.recv_timeout(Duration::from_secs(25))?;
        println!("{ready}");
        std::io::stdout().flush()?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut b = [0];
            let _ = std::io::stdin().read(&mut b);
            let _ = tx.send(());
        });
        while rx.recv_timeout(Duration::from_millis(50)).is_err() {
            if control.is_finished() {
                break;
            }
        }
        let duration = epoch.elapsed().as_secs_f64() - callback.lock().start;
        if control.is_finished() {
            control.wait()?;
        } else {
            control.stop()?;
        }
        if let Some(encoder) = callback.lock().encoder.take() {
            encoder.finish()?;
        }
        stop.store(true, Ordering::Relaxed);
        let audio_report = if let Some(audio) = audio_thread {
            audio.join().map_err(|_| "Audio thread panicked")??
        } else {
            serde_json::Value::Null
        };
        println!(
            "{}",
            serde_json::json!({"finished":true,"audio":audio_report,"duration_seconds":duration,"frames":callback.lock().frames,"video_start_seconds":ready["video_start_seconds"]})
        );
        Ok(())
    }
}
