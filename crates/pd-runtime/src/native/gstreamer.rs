//! Optional file decoder. GStreamer never owns the audio device or Pd objects.
use ::gstreamer as gst;
use gst::prelude::*;
use std::{
    ffi::{CStr, c_char},
    sync::{Arc, Mutex},
    time::Instant,
};

const MAX_SAMPLES: usize = 32 * 1024 * 1024; // 128 MiB decoded PCM per load
#[derive(Default)]
struct Decoded {
    pcm: Vec<f32>,
    channels: i32,
    rate: i32,
    error: Option<String>,
}
struct Pipeline(gst::Pipeline);
impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

fn decode(path: &str) -> Result<Decoded, String> {
    gst::init().map_err(|e| e.to_string())?;
    let pipeline = Pipeline(gst::Pipeline::new());
    let source = gst::ElementFactory::make("filesrc")
        .property("location", path)
        .build()
        .map_err(|e| e.to_string())?;
    let decoder = gst::ElementFactory::make("decodebin")
        .build()
        .map_err(|e| e.to_string())?;
    // Do not auto-select plugin factories advertised as GPL/AGPL. The host
    // remains responsible for the GStreamer distribution it installs/packages.
    let selection_type = gst::glib::Type::from_name("GstAutoplugSelectResult")
        .ok_or("decodebin selection enum missing")?;
    let selection = gst::glib::EnumClass::with_type(selection_type)
        .ok_or("Invalid decodebin selection enum")?;
    decoder.connect("autoplug-select", false, move |values| {
        let factory = values[3]
            .get::<gst::ElementFactory>()
            .expect("decodebin factory argument");
        let blocked = factory.plugin().is_none_or(|p| {
            p.license()
                .split(|c: char| !c.is_alphanumeric())
                .any(|part| part.starts_with("GPL") || part.starts_with("AGPL"))
        });
        selection.to_value(if blocked { 2 } else { 0 })
    });
    let convert = gst::ElementFactory::make("audioconvert")
        .build()
        .map_err(|e| e.to_string())?;
    let sink = gst::ElementFactory::make("appsink")
        .property("emit-signals", true)
        .property("sync", false)
        .property(
            "caps",
            gst::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("layout", "interleaved")
                .build(),
        )
        .build()
        .map_err(|e| e.to_string())?;
    pipeline
        .0
        .add_many([&source, &decoder, &convert, &sink])
        .map_err(|e| e.to_string())?;
    source.link(&decoder).map_err(|e| e.to_string())?;
    convert.link(&sink).map_err(|e| e.to_string())?;
    let pad = convert
        .static_pad("sink")
        .ok_or("audioconvert sink pad missing")?;
    decoder.connect_pad_added(move |_, new_pad| {
        let audio = new_pad
            .current_caps()
            .and_then(|c| c.structure(0).map(|s| s.name().starts_with("audio/")))
            .unwrap_or(false);
        if audio && !pad.is_linked() {
            let _ = new_pad.link(&pad);
        }
    });
    let decoded = Arc::new(Mutex::new(Decoded::default()));
    let output = decoded.clone();
    sink.connect("new-sample", false, move |values| {
        let sink = values[0]
            .get::<gst::Element>()
            .expect("appsink signal instance");
        let result = (|| -> Result<(), String> {
            let sample = sink
                .emit_by_name::<Option<gst::Sample>>("pull-sample", &[])
                .ok_or("No decoded sample")?;
            let caps = sample.caps().ok_or("Missing audio caps")?;
            let caps = caps.structure(0).ok_or("Missing audio format")?;
            let channels = caps.get::<i32>("channels").map_err(|e| e.to_string())?;
            let rate = caps.get::<i32>("rate").map_err(|e| e.to_string())?;
            if !(1..=64).contains(&channels) || rate <= 0 {
                return Err("Audio must have 1..64 channels and a positive sample rate".into());
            }
            let buffer = sample.buffer().ok_or("Missing audio buffer")?;
            let map = buffer.map_readable().map_err(|e| e.to_string())?;
            if map.len() % (4 * channels as usize) != 0 {
                return Err("Invalid PCM frame alignment".into());
            }
            let mut data = output.lock().unwrap();
            if data.channels != 0 && (data.channels != channels || data.rate != rate) {
                return Err("Audio format changed during file decoding".into());
            }
            if map.len() / 4 > MAX_SAMPLES - data.pcm.len() {
                return Err("Decoded audio exceeds the 128 MiB load limit".into());
            }
            data.channels = channels;
            data.rate = rate;
            for bytes in map.as_slice().chunks_exact(4) {
                let value = f32::from_le_bytes(bytes.try_into().unwrap());
                if !value.is_finite() {
                    return Err("Decoded audio contains nonfinite samples".into());
                }
                data.pcm.push(value);
            }
            Ok(())
        })();
        match result {
            Ok(()) => Some(gst::FlowReturn::Ok.to_value()),
            Err(error) => {
                output.lock().unwrap().error = Some(error);
                Some(gst::FlowReturn::Error.to_value())
            }
        }
    });
    pipeline
        .0
        .set_state(gst::State::Playing)
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    let bus = pipeline.0.bus().ok_or("Pipeline bus missing")?;
    let message = bus.timed_pop_filtered(
        gst::ClockTime::from_seconds(15),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    let result = match message.as_ref().map(|m| m.view()) {
        Some(gst::MessageView::Eos(_)) => Ok(()),
        Some(gst::MessageView::Error(error)) => {
            Err(format!("{} ({:?})", error.error(), error.debug()))
        }
        _ => Err(format!(
            "File decoding timed out after {:.1}s",
            started.elapsed().as_secs_f32()
        )),
    };
    drop(pipeline);
    let data = std::mem::take(&mut *decoded.lock().map_err(|_| "Decoder state poisoned")?);
    if let Some(error) = &data.error {
        return Err(error.clone());
    }
    result?;
    if data.pcm.is_empty() {
        return Err("File contains no decoded audio".into());
    }
    Ok(data)
}

unsafe extern "C" fn decode_callback(
    path: *const c_char,
    pcm: *mut *mut f32,
    len: *mut usize,
    channels: *mut i32,
    rate: *mut i32,
    error: *mut c_char,
    capacity: usize,
) -> i32 {
    let result = std::panic::catch_unwind(|| {
        let path = unsafe { CStr::from_ptr(path) }
            .to_str()
            .map_err(|e| e.to_string())?;
        decode(path)
    })
    .unwrap_or_else(|_| Err("GStreamer decoder panicked".into()));
    match result {
        Ok(data) => {
            let samples = data.pcm.into_boxed_slice();
            unsafe {
                *len = samples.len();
                *channels = data.channels;
                *rate = data.rate;
                *pcm = Box::into_raw(samples) as *mut f32;
            }
            1
        }
        Err(message) => {
            if !error.is_null() && capacity > 0 {
                let bytes = message.as_bytes();
                let n = bytes.len().min(capacity - 1);
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), error.cast(), n);
                    *error.add(n) = 0;
                }
            }
            0
        }
    }
}
unsafe extern "C" fn release_callback(pcm: *mut f32, len: usize) {
    if !pcm.is_null() {
        unsafe {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(pcm, len)));
        }
    }
}
pub(super) unsafe fn setup() {
    unsafe {
        pd_engine_sys::gpui_media_decoder(Some(decode_callback), Some(release_callback));
        pd_engine_sys::gpui_gstreamer_setup();
    }
}
