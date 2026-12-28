//! Off-thread, shared GPU rasterization for independently presented spinners.
//!
//! The process-wide cache retains one untinted size and at most two tinted
//! size/ink combinations. Callers can hold additional `Arc<Frames>` values,
//! so total memory also depends on how long callers retain them. At the
//! maximum size each tinted atlas contains about 12.7 MiB of pixel data;
//! temporary GPU and readback allocations are larger. Calls serialize on a
//! mutex and must run off the UI thread.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cosmic::iced::futures::executor::block_on;
use cosmic::iced::wgpu;

use super::Mark;

const FRAME_COUNT: u32 = 1440;
const MAX_SIZE: u32 = 48;

#[derive(Debug)]
pub struct RasterError(pub String);

impl std::fmt::Display for RasterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RasterError {}

/// A sampled, 24-second animation, shared by matching size and ink requests.
pub struct Frames {
    /// Physical width and height in pixels.
    pub size: u32,
    /// Tightly packed premultiplied BGRA8, one image per 60 Hz tick. These
    /// bytes are Wayland ARGB8888 on little-endian hosts.
    pub pixels: Vec<Vec<u8>>,
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    poses: wgpu::Buffer,
    failed: Arc<AtomicBool>,
}

struct State<G = Gpu> {
    gpu: Option<G>,
    disabled: bool,
    coverage: Option<(Image, Arc<Vec<u8>>)>,
    tinted: Vec<(Image, [u8; 4], Arc<Frames>)>,
}

impl<G> Default for State<G> {
    fn default() -> Self {
        Self {
            gpu: None,
            disabled: false,
            coverage: None,
            tinted: Vec::new(),
        }
    }
}

/// One image of a mark: the mark, and the side of the image in physical
/// pixels. What is kept is kept under both.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Image {
    mark: Mark,
    pixels: u32,
}

impl Image {
    /// What the shader is told (`raster.wgsl`, `Mark`): the image's side,
    /// and the mark's size, ring and half stroke as [`Mark`] says them
    fn shader_values(self) -> [u8; 16] {
        let mut bytes = [0; 16];
        let values = [
            self.pixels.to_ne_bytes(),
            self.mark.size().to_ne_bytes(),
            self.mark.radius().to_ne_bytes(),
            (self.mark.stroke() / 2.0).to_ne_bytes(),
        ];
        for (slot, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            *slot = value;
        }
        bytes
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

/// Rasterize `mark` at a finite physical/logical `scale` in (0, 3], using
/// straight sRGB RGBA `ink`. The mark is the one the spinner in the window
/// would be ([`Spinner::mark`](super::Spinner::mark)), so the two are the
/// same size with the same stroke.
///
/// **Make the mark on the interface's thread and hand it to the worker
/// thread that calls this.** A mark's size follows the interface size, which
/// is one for a thread ([`crate::text_style`], "One for a thread"): a mark
/// made on the worker is that of the default size, whatever the setting is.
///
/// Physical size is `ceil(size * scale)`, with geometry scaled to that
/// whole-pixel size, and an image more than [`MAX_SIZE`] across is refused.
/// Beside the interface's text a mark is 16, 18 or 20 across letter-sized
/// and 20, 22 or 24 line-sized. Of those the limit refuses, on a display
/// scaled by 3, every one but 16; by 2.5, those of 20 and more; by 2.25,
/// those of 22 and 24; and up to 2, none.
///
/// Return an error if setup, readback or scale fails, or the image is
/// refused; callers should retain their normal widget fallback. Must run off
/// the UI thread: device setup, GPU readback, tinting and cache locking can
/// all wait. Adapter selection permits software adapters: independent
/// composition can still save parent redraws. After GPU failure or readback
/// timeout, no more GPU work is submitted in this process; completed cached
/// frames remain usable.
pub fn frames(mark: Mark, scale: f32, ink: [u8; 4]) -> Result<Arc<Frames>, RasterError> {
    if !scale.is_finite() || scale <= 0.0 || scale > 3.0 {
        return Err(RasterError("unsupported spinner scale".into()));
    }
    let pixels = (mark.size() * scale).ceil() as u32;
    if pixels == 0 || pixels > MAX_SIZE {
        return Err(RasterError("unsupported spinner size".into()));
    }
    let lock = STATE.get_or_init(|| Mutex::new(State::default()));
    let mut state = lock.lock().map_err(|e| RasterError(e.to_string()))?;
    state.frames(Image { mark, pixels }, ink, |gpu, image| {
        if gpu.is_none() {
            *gpu = Some(Gpu::new()?);
        }
        match gpu {
            Some(gpu) => gpu.coverage(image),
            None => Err(RasterError("no spinner GPU".into())),
        }
    })
}

impl<G> State<G> {
    // The injected rasterizer makes the failure policy testable without an
    // adapter. Catch device panics before releasing the lock, so the cache is
    // never poisoned and completed frames survive a broken device.
    fn frames(
        &mut self,
        image: Image,
        ink: [u8; 4],
        rasterize: impl FnOnce(&mut Option<G>, Image) -> Result<Vec<u8>, RasterError>,
    ) -> Result<Arc<Frames>, RasterError> {
        if let Some((_, _, frames)) = self
            .tinted
            .iter()
            .find(|(kept, color, _)| *kept == image && *color == ink)
        {
            return Ok(Arc::clone(frames));
        }
        let coverage = match &self.coverage {
            Some((kept, coverage)) if *kept == image => Arc::clone(coverage),
            _ => {
                if self.disabled {
                    return Err(RasterError("spinner GPU disabled after failure".into()));
                }
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    rasterize(&mut self.gpu, image)
                }))
                .unwrap_or_else(|_| Err(RasterError("spinner GPU failed".into())));
                match result {
                    Ok(data) => {
                        let data = Arc::new(data);
                        self.coverage = Some((image, Arc::clone(&data)));
                        data
                    }
                    Err(error) => {
                        self.disabled = true;
                        // Keep the failed device quarantined in this static
                        // state: dropping a stalled driver here can block or
                        // panic while the cache lock is held. There is at most
                        // one device and no further submissions after failure.
                        return Err(error);
                    }
                }
            }
        };
        let frames = Arc::new(tint(image.pixels, ink, &coverage));
        if self.tinted.len() == 2 {
            self.tinted.remove(0);
        }
        self.tinted.push((image, ink, Arc::clone(&frames)));
        Ok(frames)
    }
}

fn tint(size: u32, ink: [u8; 4], coverage: &[u8]) -> Frames {
    let frame_len = (size * size) as usize;
    let pixels = coverage
        .chunks_exact(frame_len)
        .map(|frame| {
            let mut pixels = Vec::with_capacity(frame_len * 4);
            for &c in frame {
                let alpha = (u16::from(c) * u16::from(ink[3]) + 127) / 255;
                for component in [ink[2], ink[1], ink[0]] {
                    pixels.push(((u16::from(component) * alpha + 127) / 255) as u8);
                }
                pixels.push(alpha as u8);
            }
            pixels
        })
        .collect();
    Frames { size, pixels }
}

impl Gpu {
    fn new() -> Result<Self, RasterError> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        // Prefer discrete then integrated hardware, but a software adapter is
        // useful too. Some advertised adapters cannot run compute at all;
        // skip them and try the next adapter if opening a device fails.
        let mut adapters = block_on(instance.enumerate_adapters(wgpu::Backends::all()));
        adapters.sort_by_key(|adapter| match adapter.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Other => 3,
            wgpu::DeviceType::Cpu => 4,
        });
        let descriptor = wgpu::DeviceDescriptor::default();
        let (device, queue) = adapters
            .into_iter()
            .filter(|adapter| descriptor.required_limits.check_limits(&adapter.limits()))
            .find_map(|adapter| block_on(adapter.request_device(&descriptor)).ok())
            .ok_or_else(|| RasterError("no usable spinner compute adapter".into()))?;
        let failed = Arc::new(AtomicBool::new(false));
        let on_error = Arc::clone(&failed);
        device.on_uncaptured_error(Arc::new(move |_| {
            on_error.store(true, Ordering::Release);
        }));
        let on_loss = Arc::clone(&failed);
        device.set_device_lost_callback(move |_, _| {
            on_loss.store(true, Ordering::Release);
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("spinner coverage"),
            source: wgpu::ShaderSource::Wgsl(include_str!("raster.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("spinner coverage"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let poses = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spinner poses"),
            size: u64::from(FRAME_COUNT) * 8,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut pose_bytes = Vec::with_capacity(FRAME_COUNT as usize * 8);
        for frame in 0..FRAME_COUNT {
            let (start, sweep) = super::arc_at_frame(frame as usize);
            pose_bytes.extend_from_slice(&start.to_ne_bytes());
            pose_bytes.extend_from_slice(&sweep.to_ne_bytes());
        }
        queue.write_buffer(&poses, 0, &pose_bytes);
        if failed.load(Ordering::Acquire) {
            return Err(RasterError("spinner GPU setup failed".into()));
        }
        Ok(Self {
            device,
            queue,
            pipeline,
            poses,
            failed,
        })
    }

    fn coverage(&self, image: Image) -> Result<Vec<u8>, RasterError> {
        let size = image.pixels;
        if self.failed.load(Ordering::Acquire) {
            return Err(RasterError("spinner GPU device lost".into()));
        }
        let bytes = u64::from(size) * u64::from(size) * u64::from(FRAME_COUNT) * 4;
        let output = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spinner coverage"),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spinner readback"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spinner mark"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&params, 0, &image.shader_values());
        let layout = self.pipeline.get_bind_group_layout(0);
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("spinner bindings"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: output.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.poses.as_entire_binding(),
                },
            ],
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bindings, &[]);
            pass.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), FRAME_COUNT);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, bytes);
        let submission = self.queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(10)),
            })
            .map_err(|e| RasterError(e.to_string()))?;
        if self.failed.load(Ordering::Acquire) {
            return Err(RasterError("spinner GPU device lost".into()));
        }
        rx.try_recv()
            .map_err(|e| RasterError(e.to_string()))?
            .map_err(|e| RasterError(e.to_string()))?;
        let mapped = slice.get_mapped_range();
        let result = mapped
            .as_chunks::<4>()
            .0
            .iter()
            .map(|value| u32::from_ne_bytes(*value) as u8)
            .collect();
        drop(mapped);
        readback.unmap();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_style::TextStyle;

    /// The letter-sized mark beside the interface's text
    fn mark() -> Mark {
        super::super::spinner(TextStyle::Interface).mark()
    }

    /// An image of it `pixels` across
    fn image(pixels: u32) -> Image {
        Image {
            mark: mark(),
            pixels,
        }
    }

    #[test]
    fn tint_produces_premultiplied_wayland_pixels() {
        let result = tint(2, [200, 100, 50, 128], &[0, 128, 255, 255]);
        assert_eq!(
            result.pixels[0],
            [
                0, 0, 0, 0, 13, 25, 50, 64, 25, 50, 100, 128, 25, 50, 100, 128
            ]
        );
    }

    #[test]
    fn invalid_scales_fail_before_initializing_a_device() {
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, 3.01] {
            assert!(frames(mark(), scale, [255; 4]).is_err());
        }
    }

    #[test]
    fn failed_or_panicking_device_stops_submissions_but_keeps_completed_frames() {
        for panic_instead in [false, true] {
            let mut state = State::<()>::default();
            let ink = [20, 40, 60, 255];
            let cached = state.frames(image(1), ink, |_, _| Ok(vec![255])).unwrap();
            let failure = state.frames(image(2), ink, |_, _| {
                if panic_instead {
                    panic!("injected device failure");
                }
                Err(RasterError("injected timeout".into()))
            });
            assert!(failure.is_err());
            assert!(state.disabled);
            assert!(Arc::ptr_eq(
                &cached,
                &state
                    .frames(image(1), ink, |_, _| panic!("cached hit submitted work"))
                    .unwrap()
            ));
            let other_ink = [80, 40, 20, 255];
            assert_eq!(
                state
                    .frames(image(1), other_ink, |_, _| panic!(
                        "cached coverage submitted work"
                    ))
                    .unwrap()
                    .pixels[0],
                [20, 40, 80, 255]
            );
            assert!(
                state
                    .frames(image(2), ink, |_, _| panic!(
                        "disabled device submitted work"
                    ))
                    .is_err()
            );
            assert!(state.tinted.len() <= 2);
        }
    }

    #[test]
    fn failed_device_is_quarantined_without_teardown() {
        use std::sync::atomic::{AtomicBool, Ordering};
        struct Device(Arc<AtomicBool>);
        impl Drop for Device {
            fn drop(&mut self) {
                assert!(
                    self.0.load(Ordering::SeqCst),
                    "device dropped during failure handling"
                );
            }
        }
        let may_drop = Arc::new(AtomicBool::new(false));
        let mut state = State::<Device> {
            gpu: Some(Device(Arc::clone(&may_drop))),
            ..Default::default()
        };
        let ink = [1, 2, 3, 255];
        let first = state.frames(image(1), ink, |_, _| Ok(vec![255])).unwrap();
        assert!(
            state
                .frames(image(2), ink, |_, _| Err(RasterError("timeout".into())))
                .is_err()
        );
        assert!(state.gpu.is_some());
        assert!(Arc::ptr_eq(
            &first,
            &state
                .frames(image(1), ink, |_, _| panic!("cache miss"))
                .unwrap()
        ));
        assert!(
            state
                .frames(image(2), ink, |_, _| panic!("device reused"))
                .is_err()
        );
        may_drop.store(true, Ordering::SeqCst);
    }

    #[test]
    fn animation_closes_after_twenty_four_seconds() {
        assert_eq!(super::super::frame_index(Duration::from_secs(24)), 0);
        assert_eq!(
            super::super::arc_at_frame(1440),
            super::super::arc_at_frame(0)
        );
        let (before, _) = super::super::arc_at_frame(1439);
        let (after, _) = super::super::arc_at_frame(0);
        let distance = (before - after + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        assert!(distance.abs() < 0.1);
    }

    // Independent geometric oracle: distance to the circular arc or to its
    // round end caps, in logical coordinates, then a one-physical-pixel edge.
    // Angles come from the public fallback API, not a second motion formula;
    // the ring and the stroke are the mark's.
    fn expected_coverage(mark: Mark, size: u32, x: u32, y: u32, frame: usize) -> u8 {
        let (start, sweep) = super::super::arc_at_frame(frame);
        let (start, sweep) = (f64::from(start), f64::from(sweep));
        let (across, radius, half) = (
            f64::from(mark.size()),
            f64::from(mark.radius()),
            f64::from(mark.stroke()) / 2.0,
        );
        let scale = f64::from(size) / across;
        let px = (f64::from(x) + 0.5) / scale - across / 2.0;
        let py = (f64::from(y) + 0.5) / scale - across / 2.0;
        let angle = (py.atan2(px) - start).rem_euclid(std::f64::consts::TAU);
        let distance = if angle <= sweep {
            (px.hypot(py) - radius).abs()
        } else {
            let cap = |a: f64| (px - radius * a.cos()).hypot(py - radius * a.sin());
            cap(start).min(cap(start + sweep))
        };
        (((half - distance) * scale + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// The mark on a surface of its own is the spinner in the window: at
    /// each interface size and in both relations to its text, the image at
    /// a scale of 1 is the spinner's box across, and the shader is told
    /// that size and the stroke of the one rule.
    #[test]
    fn the_mark_on_its_own_surface_is_the_spinner_in_the_window() {
        use cosmic::iced::Length;
        let number =
            |bytes: &[u8]| f32::from_ne_bytes(bytes.try_into().expect("four bytes of a number"));
        for size in crate::view::InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let beside = TextStyle::Interface;
            for (line_sized, across) in
                [(false, beside.letter_sized()), (true, beside.line_sized())]
            {
                let spinner = super::super::spinner(beside);
                let spinner = if line_sized {
                    spinner.line_sized()
                } else {
                    spinner
                };
                let mark = spinner.mark();
                let native: cosmic::Element<'_, ()> = spinner.into();
                let across = f32::from(across);
                assert_eq!(
                    native.as_widget().size().width,
                    Length::Fixed(across),
                    "{size:?}"
                );
                assert_eq!(mark.size(), across, "{size:?}");
                assert_eq!(mark.stroke(), across / 8.0 + 0.5, "{size:?}");
                let image = Image {
                    mark,
                    pixels: (mark.size() * 1.0).ceil() as u32,
                };
                let told = image.shader_values();
                assert_eq!(
                    u32::from_ne_bytes([told[0], told[1], told[2], told[3]]),
                    across as u32
                );
                assert_eq!(number(&told[4..8]), across, "{size:?}");
                assert_eq!(
                    number(&told[8..12]),
                    (across - mark.stroke()) / 2.0,
                    "{size:?}"
                );
                assert_eq!(number(&told[12..16]), mark.stroke() / 2.0, "{size:?}");
            }
        }
    }

    /// What is kept of one mark is not given for another of the same
    /// image size: a mark 16 across at a scale of 1.25 and one 20 across
    /// at a scale of 1 are both 20 pixels
    #[test]
    fn frames_kept_of_one_mark_are_not_another_marks() {
        let _size =
            crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Fourteen);
        let letter = super::super::spinner(TextStyle::Interface);
        let line = super::super::spinner(TextStyle::Interface).line_sized();
        let mut state = State::<()>::default();
        let ink = [1, 2, 3, 255];
        let pixels = 20;
        let first = state
            .frames(
                Image {
                    mark: letter.mark(),
                    pixels,
                },
                ink,
                |_, _| Ok(vec![255; 400]),
            )
            .expect("the first mark");
        let second = state
            .frames(
                Image {
                    mark: line.mark(),
                    pixels,
                },
                ink,
                |_, _| Ok(vec![0; 400]),
            )
            .expect("the second mark is drawn, not found");
        assert!(!Arc::ptr_eq(&first, &second));
        assert_ne!(first.pixels[0], second.pixels[0]);
    }

    /// That the shader draws the mark it is told: its size, its ring and its
    /// stroke, against the geometry worked out here. **No other test holds
    /// this.** The tests that run by default see what the shader is told
    /// (`the_mark_on_its_own_surface_is_the_spinner_in_the_window`), and a
    /// shader that used none of it would pass them, in CI as well, where
    /// there is no adapter. So run this by hand after any change to this
    /// module or to `raster.wgsl`, on a machine with a working wgpu adapter
    /// to compare with: `cargo test -p household-widgets --features spinner-gpu --locked
    /// busy::raster::tests::adapter_matches_fallback_geometry -- --ignored`.
    #[test]
    #[ignore = "requires a working wgpu adapter"]
    fn adapter_matches_fallback_geometry() {
        let ink = [201_u8, 113, 47, 173];
        let _size =
            crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Fourteen);
        let marks = [
            mark(),
            super::super::spinner(TextStyle::Interface)
                .line_sized()
                .mark(),
        ];
        for (mark, scale) in marks
            .into_iter()
            .flat_map(|mark| [1.25, 1.5, 2.0].map(|scale| (mark, scale)))
        {
            let frames = frames(mark, scale, ink).expect("working GPU adapter and production WGSL");
            assert_eq!(frames.size, (mark.size() * scale).ceil() as u32);
            assert_eq!(frames.pixels.len(), super::super::SPINNER_FRAME_COUNT);
            assert!(
                frames.pixels[0].as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                "the minimum sweep must produce a visible round dot"
            );
            // Samples include expanding, contracting, their boundaries and
            // both sides of the 24-second seam.
            for frame in [0, 1, 45, 89, 90, 91, 135, 179, 180, 270, 720, 1350, 1439] {
                let image = &frames.pixels[frame];
                assert_eq!(image.len(), (frames.size * frames.size * 4) as usize);
                for y in 0..frames.size {
                    for x in 0..frames.size {
                        let coverage = expected_coverage(mark, frames.size, x, y, frame);
                        let alpha = (u16::from(coverage) * u16::from(ink[3]) + 127) / 255;
                        let channel = |c: u8| ((u16::from(c) * alpha + 127) / 255) as u8;
                        let expected = [
                            channel(ink[2]),
                            channel(ink[1]),
                            channel(ink[0]),
                            alpha as u8,
                        ];
                        let offset = ((y * frames.size + x) * 4) as usize;
                        for (component, (&actual, &reference)) in image[offset..offset + 4]
                            .iter()
                            .zip(expected.iter())
                            .enumerate()
                        {
                            assert!(
                                actual.abs_diff(reference) <= 3,
                                "scale {scale}, frame {frame}, ({x},{y}), component {component}: GPU {actual}, fallback {reference}"
                            );
                        }
                    }
                }
            }
            assert_eq!(super::super::frame_index(Duration::from_secs(24)), 0);
            assert_eq!(
                super::super::frame_index(Duration::from_millis(23_999)),
                1439
            );
        }
    }
}
