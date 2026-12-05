#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod renderer;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct Running {
    window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    context: egui::Context,
    input: egui_winit::State,
    desktop: desktop::Desktop,
    renderer: renderer::Renderer,
    repaint_at: Option<Instant>,
    surface_size: Option<[NonZeroU32; 2]>,
    deferred_textures: egui::TexturesDelta,
}

impl Running {
    fn new(
        event_loop: &ActiveEventLoop,
        project_path: Option<&std::path::Path>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("Thermos — Thermal Engineering & Insulation Analyzer")
                    .with_inner_size(LogicalSize::new(1180.0, 820.0))
                    .with_min_inner_size(LogicalSize::new(700.0, 540.0)),
            )?,
        );
        let surface =
            softbuffer::Surface::new(&softbuffer::Context::new(window.clone())?, window.clone())?;
        let context = egui::Context::default();
        let input = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(4096),
        );
        let desktop = desktop::Desktop::new(&context, project_path);
        window.request_redraw();
        Ok(Self {
            window,
            surface,
            context,
            input,
            desktop,
            renderer: renderer::Renderer::default(),
            repaint_at: None,
            surface_size: None,
            deferred_textures: egui::TexturesDelta::default(),
        })
    }

    fn redraw(&mut self) -> Result<(), softbuffer::SoftBufferError> {
        let size = self.window.inner_size();
        let output = self
            .context
            .run(self.input.take_egui_input(&self.window), |context| {
                self.desktop.show(context)
            });
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay);
        self.repaint_at = Instant::now().checked_add(delay);
        self.deferred_textures.append(output.textures_delta);
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        if self.surface_size != Some([width, height]) {
            self.surface.resize(width, height)?;
            self.surface_size = Some([width, height]);
        }
        let jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let mut buffer = self.surface.buffer_mut()?;
        self.renderer.render(
            &mut buffer,
            [size.width as usize, size.height as usize],
            output.pixels_per_point,
            jobs,
            std::mem::take(&mut self.deferred_textures),
        );
        self.window.pre_present_notify();
        buffer.present()
    }
}

struct Application {
    window: Option<Running>,
    project_path: Option<PathBuf>,
    fatal: Option<String>,
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            match Running::new(event_loop, self.project_path.as_deref()) {
                Ok(window) => self.window = Some(window),
                Err(error) => {
                    self.fatal = Some(error.to_string());
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self
            .window
            .as_mut()
            .filter(|window| window.window.id() == id)
        else {
            return;
        };
        let response = window.input.on_window_event(&window.window, &event);
        if response.repaint && !matches!(&event, WindowEvent::RedrawRequested) {
            window.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => {
                window.desktop.request_close();
                window.window.request_redraw();
            }
            WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(error) = window.redraw() {
                    self.fatal = Some(error.to_string());
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(_) => window.window.request_redraw(),
            _ => {}
        }
        if window.desktop.quitting {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = &mut self.window
            && let Some(next) = window.repaint_at
        {
            if next <= Instant::now() {
                window.window.request_redraw();
                window.repaint_at = None;
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                return;
            }
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Application {
        window: None,
        project_path: std::env::args_os().nth(1).map(PathBuf::from),
        fatal: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(error) = app.fatal {
        return Err(error.into());
    }
    Ok(())
}
