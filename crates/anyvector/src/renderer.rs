//! What draws the window. Normally wgpu does, on the graphics card: with DirectX 12 or Vulkan, or with OpenGL from 3.3
//! on. Some graphics cards and drivers are too old for it, so there are two more ways: eframe's own OpenGL renderer,
//! which makes do with OpenGL 2, and wgpu without the graphics card, on the software adapter of Windows (WARP) or of
//! Mesa (lavapipe). AnyVector tries one after the other until its window opens, and says why when none works.
//! Options ▸ Global ▸ "Use hardware acceleration" turned off puts the software adapter first, and the variable
//! `ANYVECTOR_RENDERER=gl` puts OpenGL first, as Options ▸ Global ▸ "Drawing method" does.

use crate::settings::{DrawWith, GraphicsCard};
use eframe::egui_wgpu::wgpu::{Backend, DeviceType};
use eframe::egui_wgpu::{NativeAdapterSelectorMethod, Renderer, RendererOptions, WgpuSetup};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The variable that puts OpenGL first: `gl` (or `glow`, `opengl`).
pub const ENV: &str = "ANYVECTOR_RENDERER";

/// Set by [`restart_with_opengl`]: AnyVector chose OpenGL itself, not the user, so an update that
/// starts AnyVector again lets it try wgpu first.
#[cfg(target_os = "linux")]
pub const FALLBACK_ENV: &str = "ANYVECTOR_RENDERER_FALLBACK";

/// A way to draw the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// wgpu on the graphics card. On Linux also on Mesa's software adapter when there is no card, since Mesa's OpenGL
    /// would not be faster then.
    Card,
    /// eframe's OpenGL renderer.
    OpenGl,
    /// wgpu on the software adapter.
    Software,
}

/// The ways to draw the window, in the order to try them. `renderer` is the value of [`ENV`], `accelerated` is
/// Options ▸ Global ▸ "Use hardware acceleration", `with` its "Drawing method".
pub fn ways(renderer: Option<&str>, accelerated: bool, with: DrawWith) -> [Way; 3] {
    match renderer.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("gl" | "glow" | "opengl") => [Way::OpenGl, Way::Card, Way::Software],
        _ => match (accelerated, with) {
            (true, DrawWith::Automatic) => [Way::Card, Way::OpenGl, Way::Software],
            (true, DrawWith::OpenGl) => [Way::OpenGl, Way::Card, Way::Software],
            (false, DrawWith::Automatic) => [Way::Software, Way::Card, Way::OpenGl],
            (false, DrawWith::OpenGl) => [Way::Software, Way::OpenGl, Way::Card],
        },
    }
}

impl Way {
    /// Sets eframe up to draw the window this way.
    pub fn set_up(self, card: GraphicsCard, options: &mut eframe::NativeOptions) {
        if self == Way::OpenGl {
            options.renderer = eframe::Renderer::Glow;
        } else if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
            // on Linux the graphics card is wgpu's own choice, which ends with the software adapter, unless the user chose
            if self == Way::Software || card != GraphicsCard::Automatic || !cfg!(target_os = "linux") {
                setup.native_adapter_selector = Some(self.selector(card));
            }
        }
    }

    /// Chooses wgpu's adapter for this way, or says that there is none.
    pub fn selector(self, card: GraphicsCard) -> NativeAdapterSelectorMethod {
        Arc::new(move |adapters, surface| {
            let usable: Vec<_> = adapters.iter().filter(|a| surface.is_none_or(|s| a.is_surface_supported(s))).collect();
            let kinds: Vec<DeviceType> = usable.iter().map(|a| a.get_info().device_type).collect();
            self.pick(card, &kinds).map(|i| usable[i].clone()).ok_or_else(|| {
                let found: Vec<String> = adapters.iter().map(|a| a.get_info().name).collect();
                format!("no adapter of this kind among [{}]", found.join(", "))
            })
        })
    }

    /// Which of these adapters it is: the first of the best kind, in wgpu's own order.
    fn pick(self, card: GraphicsCard, kinds: &[DeviceType]) -> Option<usize> {
        let rank = |k: DeviceType| match k {
            DeviceType::IntegratedGpu if card == GraphicsCard::Integrated => 0,
            DeviceType::DiscreteGpu => 1,
            DeviceType::IntegratedGpu => 2,
            DeviceType::Other => 3,
            DeviceType::VirtualGpu => 4,
            DeviceType::Cpu => 5,
        };
        (0..kinds.len()).filter(|&i| (kinds[i] == DeviceType::Cpu) == (self == Way::Software)).min_by_key(|&i| rank(kinds[i]))
    }

    fn name(self) -> &'static str {
        match self {
            Way::Card => "DirectX 12, Vulkan",
            Way::OpenGl => "OpenGL",
            Way::Software => "Software",
        }
    }
}

/// Runs AnyVector the first way that opens its window. `run` gets the way, why the ways before it didn't work, and a
/// flag to set once the renderer works and the app is being created. When no way works, the reasons come back, a line
/// for each.
pub fn run_first(ways: &[Way], run: impl Fn(Way, &[String], Arc<AtomicBool>) -> eframe::Result<()>) -> Result<eframe::Result<()>, Vec<String>> {
    let mut failed = vec![];
    for &way in ways {
        let started = Arc::new(AtomicBool::new(false));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(way, &failed, Arc::clone(&started))));
        if started.load(Ordering::SeqCst) {
            // the app ran: its errors and panics are its own
            return Ok(result.unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
        }
        let (reason, window) = match result {
            Ok(Ok(())) => return Ok(Ok(())),
            // no window system, or a window that couldn't be made: the other ways wouldn't do better
            Ok(Err(e @ (eframe::Error::Winit(_) | eframe::Error::WinitEventLoop(_)))) => (e.to_string(), false),
            // (its own text lists all that was asked for)
            Ok(Err(eframe::Error::NoGlutinConfigs(_, e))) => (e.to_string(), true),
            Ok(Err(e)) => (e.to_string(), true),
            // a driver without a usable device or pixel format makes wgpu and eframe panic
            Err(panic) => (panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into()), true),
        };
        failed.push(format!("{}: {reason}", way.name()));
        if !window {
            break;
        }
    }
    Err(failed)
}

/// The way that opened the window, and why the ways before it didn't work.
static OPENED: Mutex<Option<(Way, Vec<String>)>> = Mutex::new(None);

/// Keeps for the Options and Help ▸ System Info which way opened the window. `failed` says why the ways before it didn't.
pub fn opened(way: Way, failed: &[String]) {
    *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some((way, failed.to_vec()));
}

/// Why the ways before the one that opened the window didn't work.
pub fn failed() -> Vec<String> {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, failed)| failed.clone()).unwrap_or_default()
}

/// Whether the window is drawn without the graphics card because nothing else worked, not because the user wants it.
pub fn card_unusable() -> bool {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(way, failed)| *way == Way::Software && !failed.is_empty())
}

/// Windows' software adapter (WARP) takes about 3 times as long to draw the window when the shader has a sampler, as
/// egui's has: 0.2 to 0.3 seconds for each picture of the main window. So it gets the shader without one (`vendor/egui-wgpu`).
/// To be called before the first frame, which brings the textures.
pub fn quicken_software(cc: &eframe::CreationContext<'_>, dithering: bool) {
    let Some(rs) = &cc.wgpu_render_state else { return };
    let adapter = rs.adapter.get_info();
    if needs_no_sampler(adapter.backend, adapter.device_type) {
        *rs.renderer.write() = Renderer::new(&rs.device, rs.target_format, RendererOptions { dithering, without_sampler: true, ..Default::default() });
    }
}

fn needs_no_sampler(backend: Backend, kind: DeviceType) -> bool {
    backend == Backend::Dx12 && kind == DeviceType::Cpu
}

/// Says in a message box that the window can't open, and why: otherwise the program would just not appear.
pub fn say_no_window(failed: &[String]) {
    let text = no_window_text(failed);
    eprintln!("{text}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(vector_core::APP_NAME).set_description(text).show();
}

fn no_window_text(failed: &[String]) -> String {
    format!("{}\n\n{}", crate::i18n::t("AnyVector can't open its window on this computer. A newer driver for the graphics card may help."), failed.join("\n"))
}

/// Starts AnyVector again with OpenGL: the same program, arguments and environment plus
/// `ANYVECTOR_RENDERER=gl`, in this process (exec). A fresh start, as the failed attempt may
/// have left the display connection or the graphics driver half set up. Only returns if that
/// fails.
///
/// In an AppImage the program is in a folder that lives as long as a process holds the runtime's
/// pipe (a mounted AppImage) or as long as the process the runtime waits for (an extracted one).
/// Replacing this process keeps its id and its open files, so the folder stays; a child process
/// would lose it when this one ended. The program is started directly, not through AppRun, with
/// the environment AppRun prepared.
#[cfg(target_os = "linux")]
pub fn restart_with_opengl() -> std::io::Error {
    use std::os::unix::process::CommandExt as _;
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return e,
    };
    let mut args = std::env::args_os();
    let mut cmd = std::process::Command::new(exe);
    if let Some(arg0) = args.next() {
        cmd.arg0(arg0);
    }
    cmd.args(args).env(ENV, "gl").env(FALLBACK_ENV, "1").exec()
}

/// Whether the computer has an integrated and a dedicated graphics card to choose from. (With OpenGL the system
/// chooses, and what there is isn't known.)
pub fn has_two_cards(cc: &eframe::CreationContext<'_>) -> bool {
    cc.wgpu_render_state.as_ref().is_some_and(|rs| two_cards(&rs.available_adapters.iter().map(|a| a.get_info().device_type).collect::<Vec<_>>()))
}

fn two_cards(kinds: &[DeviceType]) -> bool {
    kinds.contains(&DeviceType::DiscreteGpu) && kinds.contains(&DeviceType::IntegratedGpu)
}

/// Whether the window can be drawn without the graphics card: on Windows always, on Linux when Mesa's software adapter
/// is installed (wgpu lists it while it draws the window).
pub fn has_software(cc: &eframe::CreationContext<'_>) -> bool {
    cfg!(windows) || cc.wgpu_render_state.as_ref().is_some_and(|rs| rs.available_adapters.iter().any(|a| a.get_info().device_type == DeviceType::Cpu))
}

/// The OpenGL renderer drawing the window, for Help ▸ System Info, like the wgpu adapter's name:
/// "llvmpipe (LLVM 17.0.6, 256 bits) (OpenGL, 4.5 (Core Profile) Mesa 24.0.5)". Empty when the
/// window is drawn with wgpu.
pub fn opengl_name(cc: &eframe::CreationContext<'_>) -> String {
    use eframe::glow::HasContext as _;
    let Some(gl) = cc.gl.as_ref() else { return String::new() };
    // SAFETY: plain queries on the window's current OpenGL context
    let (renderer, version) = unsafe { (gl.get_parameter_string(eframe::glow::RENDERER), gl.get_parameter_string(eframe::glow::VERSION)) };
    describe_opengl(&renderer, &version)
}

/// "{renderer} (OpenGL, {version})", without the "OpenGL" OpenGL ES puts in front of its version.
fn describe_opengl(renderer: &str, version: &str) -> String {
    let version = version.trim();
    let version = version.strip_prefix("OpenGL").map(str::trim_start).unwrap_or(version);
    format!("{} (OpenGL, {version})", renderer.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn opengl_is_described_like_a_wgpu_adapter() {
        assert_eq!(
            describe_opengl("llvmpipe (LLVM 17.0.6, 256 bits)", "4.5 (Core Profile) Mesa 24.0.5"),
            "llvmpipe (LLVM 17.0.6, 256 bits) (OpenGL, 4.5 (Core Profile) Mesa 24.0.5)"
        );
        assert_eq!(describe_opengl("Mali-G52 ", "OpenGL ES 3.2 Mesa 24.0.5\n"), "Mali-G52 (OpenGL, ES 3.2 Mesa 24.0.5)");
    }

    /// The graphics card first, OpenGL before the software adapter; the option and the variable change the order.
    #[test]
    fn the_ways_to_draw_the_window() {
        use Way::*;
        for v in [None, Some(""), Some("wgpu"), Some("vulkan"), Some("gles")] {
            assert_eq!(ways(v, true, DrawWith::Automatic), [Card, OpenGl, Software], "{v:?}");
            assert_eq!(ways(v, false, DrawWith::Automatic), [Software, Card, OpenGl], "{v:?}");
            assert_eq!(ways(v, true, DrawWith::OpenGl), [OpenGl, Card, Software], "{v:?}");
            assert_eq!(ways(v, false, DrawWith::OpenGl), [Software, OpenGl, Card], "{v:?}");
        }
        for v in ["gl", "GL", "glow", " opengl ", "OpenGL"] {
            assert_eq!(ways(Some(v), true, DrawWith::Automatic)[0], OpenGl, "{v:?}");
            assert_eq!(ways(Some(v), false, DrawWith::Automatic)[0], OpenGl, "{v:?}");
        }
        let mut o = eframe::NativeOptions::default();
        OpenGl.set_up(GraphicsCard::Automatic, &mut o);
        assert_eq!(o.renderer, eframe::Renderer::Glow);
    }

    /// A PC whose graphics card wgpu can't use still has the software adapter: that one doesn't count as the card, so
    /// that OpenGL gets its turn (#168).
    #[test]
    fn the_software_adapter_is_not_the_graphics_card() {
        use DeviceType::*;
        assert_eq!(Way::Card.pick(GraphicsCard::Automatic, &[Cpu]), None);
        assert_eq!(Way::Card.pick(GraphicsCard::Automatic, &[]), None);
        assert_eq!(Way::Card.pick(GraphicsCard::Automatic, &[Cpu, IntegratedGpu, DiscreteGpu, DiscreteGpu]), Some(2));
        assert_eq!(Way::Card.pick(GraphicsCard::Automatic, &[VirtualGpu, Cpu, Other]), Some(2));
        assert_eq!(Way::Software.pick(GraphicsCard::Automatic, &[DiscreteGpu, Cpu, Cpu]), Some(1));
        assert_eq!(Way::Software.pick(GraphicsCard::Automatic, &[DiscreteGpu, IntegratedGpu]), None);
    }

    /// What `run_first` tries when the ways end like this, and what comes of it.
    /// The card the user chose, when the computer has it (#200).
    #[test]
    fn the_card_the_user_chose() {
        use DeviceType::*;
        let pick = |card, kinds: &[DeviceType]| Way::Card.pick(card, kinds).map(|i| kinds[i]);
        let both = [Cpu, DiscreteGpu, IntegratedGpu, DiscreteGpu];
        assert_eq!(pick(GraphicsCard::Integrated, &both), Some(IntegratedGpu));
        assert_eq!(pick(GraphicsCard::Dedicated, &both), Some(DiscreteGpu));
        assert_eq!(pick(GraphicsCard::Automatic, &both), Some(DiscreteGpu));
        assert_eq!(pick(GraphicsCard::Integrated, &[Cpu, DiscreteGpu]), Some(DiscreteGpu), "a computer without one");
        assert_eq!(pick(GraphicsCard::Dedicated, &[IntegratedGpu]), Some(IntegratedGpu));
        assert_eq!(pick(GraphicsCard::Integrated, &[Cpu]), None);
        assert_eq!(Way::Software.pick(GraphicsCard::Integrated, &both), Some(0), "without a card");
        // on Linux wgpu goes on choosing by itself until the user does
        let chosen = |card| {
            let mut o = eframe::NativeOptions::default();
            Way::Card.set_up(card, &mut o);
            matches!(&o.wgpu_options.wgpu_setup, WgpuSetup::CreateNew(s) if s.native_adapter_selector.is_some())
        };
        assert_eq!([GraphicsCard::Automatic, GraphicsCard::Integrated, GraphicsCard::Dedicated].map(chosen), [!cfg!(target_os = "linux"), true, true]);
        assert!(two_cards(&both) && !two_cards(&[Cpu, DiscreteGpu, DiscreteGpu]) && !two_cards(&[IntegratedGpu, Cpu]));
    }

    /// Only the software adapter of Windows gets the shader without the sampler.
    #[test]
    fn who_draws_without_the_sampler() {
        assert!(needs_no_sampler(Backend::Dx12, DeviceType::Cpu));
        assert!(!needs_no_sampler(Backend::Dx12, DeviceType::IntegratedGpu));
        assert!(!needs_no_sampler(Backend::Vulkan, DeviceType::Cpu), "lavapipe");
    }

    /// What Options and System Info say about the ways that didn't work.
    #[test]
    fn the_reasons_are_kept() {
        let reasons = ["DirectX 12, Vulkan: none".to_string(), "OpenGL: 1.1".to_string()];
        opened(Way::Software, &reasons);
        assert!(card_unusable());
        assert_eq!(failed(), reasons);
        opened(Way::OpenGl, &reasons[..1]);
        assert!(!card_unusable(), "OpenGL is the graphics card");
        opened(Way::Software, &[]);
        assert!(!card_unusable(), "the user turned it off");
        assert!(failed().is_empty());
    }

    fn try_ways(end: impl Fn(Way, &AtomicBool) -> eframe::Result<()>) -> (Vec<Way>, std::thread::Result<Result<eframe::Result<()>, Vec<String>>>) {
        let tried = RefCell::new(vec![]);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_first(&ways(None, true, DrawWith::Automatic), |way, failed, started| {
                assert_eq!(failed.len(), tried.borrow().len(), "each way knows why the ones before it failed");
                tried.borrow_mut().push(way);
                end(way, &started)
            })
        }));
        (tried.into_inner(), result)
    }

    #[test]
    fn the_next_way_is_tried_until_the_window_opens() {
        use Way::*;
        let no_adapter = || -> eframe::Result<()> { Err(eframe::Error::Wgpu(eframe::egui_wgpu::WgpuError::CustomNativeAdapterSelectionError("no card".into()))) };
        let opens = |started: &AtomicBool| -> eframe::Result<()> {
            started.store(true, Ordering::SeqCst);
            Ok(())
        };
        // wgpu has no adapter or panics: OpenGL opens the window
        let (tried, result) = try_ways(|way, started| if way == Card { no_adapter() } else { opens(started) });
        assert_eq!(tried, [Card, OpenGl]);
        assert!(matches!(result, Ok(Ok(Ok(())))));
        let (tried, _) = try_ways(|way, started| if way == Card { panic!("The surface isn't supported by this adapter") } else { opens(started) });
        assert_eq!(tried, [Card, OpenGl]);
        // the first way works, or the window is closed before it opened: nothing else is tried
        assert_eq!(try_ways(|_, started| opens(started)).0, [Card]);
        assert_eq!(try_ways(|_, _| Ok(())).0, [Card]);
        // once the app ran, its error or panic is passed on
        let (tried, result) = try_ways(|_, started| opens(started).and_then(|_| no_adapter()));
        assert_eq!(tried, [Card]);
        assert!(matches!(result, Ok(Ok(Err(_)))));
        let (tried, result) = try_ways(|_, started| opens(started).map(|_| panic!("a bug")));
        assert_eq!(tried, [Card]);
        assert!(result.is_err());
    }

    #[test]
    fn no_way_works_and_the_message_says_why() {
        use Way::*;
        let (tried, result) = try_ways(|way, _| match way {
            Card => Err(eframe::Error::Wgpu(eframe::egui_wgpu::WgpuError::CustomNativeAdapterSelectionError("no card".into()))),
            OpenGl => panic!("no pixel format"),
            Software => panic!("{}", "no device".to_string()),
        });
        assert_eq!(tried, [Card, OpenGl, Software]);
        let failed = result.unwrap().unwrap_err();
        let text = no_window_text(&failed);
        for part in ["AnyVector can't open its window", "DirectX 12, Vulkan: ", "no card", "\nOpenGL: no pixel format", "\nSoftware: no device"] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }
}
