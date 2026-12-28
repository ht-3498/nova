#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod compositor;
mod intent;
mod net;
mod scheduler;

use compositor::{ClickAction, Compositor, DEFAULT_URL, RectInstance};
use intent::{IntentRoute, resolve_intent};
use net::{NetClient, NetEvent};
use scheduler::{TabScheduler, TabState, WakeSchedule};
use std::sync::Arc;
use std::time::Instant;
use wgpu::util::DeviceExt;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

const BASE_INSTANCE_CAPACITY: usize = 32;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ScreenUniform {
    viewport_size: [f32; 2],
    _pad: [f32; 2],
}

struct GpuState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    ui_pipeline: wgpu::RenderPipeline,
    screen_buffer: wgpu::Buffer,
    screen_bind_group: wgpu::BindGroup,
    instance_buffer: Option<wgpu::Buffer>,
    instance_capacity: usize,
}

struct NovaApp {
    window: Option<Arc<Window>>,
    gpu: Option<GpuState>,
    compositor: Compositor,
    scheduler: TabScheduler,
    net: NetClient,
    initial_nav_sent: bool,
    focused: bool,
    last_frame: Instant,
    last_render: Instant,
}

impl Default for NovaApp {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            window: None,
            gpu: None,
            compositor: Compositor::default(),
            scheduler: TabScheduler::default(),
            net: NetClient::spawn(),
            initial_nav_sent: false,
            focused: true,
            last_frame: now,
            last_render: now,
        }
    }
}

impl NovaApp {
    fn sync_title(&self) {
        if let Some(window) = &self.window {
            let idx = self.compositor.active_tab + 1;
            let total = self.compositor.tabs.len();
            let addr = if self.compositor.address_focused {
                format!("{}|", self.compositor.address_text)
            } else {
                self.compositor.active_url().to_owned()
            };
            let _ = window.set_title(&format!("Nova [{idx}/{total}] - {addr}"));
        }
    }

    fn poll_net_events(&mut self) {
        let mut updated = false;
        while let Ok(ev) = self.net.event_rx.try_recv() {
            updated = true;
            match ev {
                NetEvent::Loaded(summary) => {
                    self.compositor.apply_page_summary(
                        summary.tab_index,
                        summary.status,
                        summary.card_count as usize,
                    );
                    self.sync_title();
                }
                NetEvent::Error { tab_index, .. } => {
                    self.compositor.set_tab_error(tab_index);
                    self.sync_title();
                }
            }
        }
        if updated && let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn navigate_tab(&mut self, tab_index: usize, url: &str) {
        self.compositor.set_tab_loading(tab_index);
        self.net.navigate(tab_index, url);
        self.sync_title();
    }

    fn viewport_size(&self) -> (f32, f32) {
        if let Some(gpu) = &self.gpu {
            (gpu.config.width as f32, gpu.config.height as f32)
        } else if let Some(window) = &self.window {
            let s = window.inner_size();
            (s.width.max(1) as f32, s.height.max(1) as f32)
        } else {
            (1200.0, 800.0)
        }
    }
}

impl ApplicationHandler for NovaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("Nova [1/1] - https://www.google.com")
                .with_inner_size(winit::dpi::LogicalSize::new(1200.0, 800.0));
            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("failed to create window"),
            );
            window.set_ime_allowed(true);

            let size = window.inner_size();
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let surface = instance
                .create_surface(window.clone())
                .expect("failed to create surface");

            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    ..Default::default()
                }))
                .expect("no suitable GPU adapter");

            let (device, queue) = pollster::block_on(adapter.request_device(
                &wgpu::DeviceDescriptor::default(),
            ))
            .expect("failed to create GPU device");

            let caps = surface.get_capabilities(&adapter);
            let format = caps
                .formats
                .iter()
                .copied()
                .find(|f| {
                    matches!(
                        f,
                        wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                    )
                })
                .unwrap_or(caps.formats[0]);

            let width = size.width.max(1);
            let height = size.height.max(1);

            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width,
                height,
                present_mode: wgpu::PresentMode::AutoVsync,
                alpha_mode: caps.alpha_modes[0],
                view_formats: vec![],
                desired_maximum_frame_latency: 2,
                color_space: wgpu::SurfaceColorSpace::Auto,
            };
            surface.configure(&device, &config);

            let screen_uniform = ScreenUniform {
                viewport_size: [width as f32, height as f32],
                _pad: [0.0, 0.0],
            };
            let screen_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&screen_uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

            let bind_group_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: None,
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    }],
                });

            let screen_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: screen_buffer.as_entire_binding(),
                }],
            });

            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&bind_group_layout)],
                immediate_size: 0,
            });

            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(include_str!("compositor/ui.wgsl").into()),
            });

            let instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (BASE_INSTANCE_CAPACITY * std::mem::size_of::<RectInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<RectInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &[
                            wgpu::VertexAttribute {
                                offset: 0,
                                shader_location: 0,
                                format: wgpu::VertexFormat::Float32x2,
                            },
                            wgpu::VertexAttribute {
                                offset: 8,
                                shader_location: 1,
                                format: wgpu::VertexFormat::Float32x2,
                            },
                            wgpu::VertexAttribute {
                                offset: 16,
                                shader_location: 2,
                                format: wgpu::VertexFormat::Float32,
                            },
                            wgpu::VertexAttribute {
                                offset: 24,
                                shader_location: 3,
                                format: wgpu::VertexFormat::Float32x4,
                            },
                        ],
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

            self.window = Some(window);
            self.gpu = Some(GpuState {
                surface,
                device,
                queue,
                config,
                ui_pipeline,
                screen_buffer,
                screen_bind_group,
                instance_buffer,
                instance_capacity: BASE_INSTANCE_CAPACITY,
            });
        }

        if !self.initial_nav_sent {
            self.initial_nav_sent = true;
            self.navigate_tab(0, DEFAULT_URL);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_net_events();

        let now = Instant::now();
        let froze_now = self.scheduler.poll_freeze(now);

        if froze_now || self.scheduler.state == TabState::Frozen {
            self.compositor.clear_inactive_tabs();
            if let Some(gpu) = &mut self.gpu
                && let Some(buf) = gpu.instance_buffer.take()
            {
                buf.destroy();
                gpu.instance_capacity = 0;
            }
        }

        let animating =
            self.compositor.is_animating() || matches!(self.scheduler.state, TabState::Active);

        match self.scheduler.next_wake(now, self.last_render, animating) {
            WakeSchedule::WaitForever => {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            WakeSchedule::WaitUntil(deadline) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                if !froze_now
                    && self.scheduler.state != TabState::Frozen
                    && deadline <= now
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let now = Instant::now();
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.compositor.address_focused {
                    self.compositor.append_address_text(&text);
                    self.sync_title();
                    self.scheduler.on_user_input(now);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (vw, _) = self.viewport_size();
                let prev_hover = self.compositor.hover_tab;
                let prev_close = self.compositor.hover_close;
                let prev_add = self.compositor.hover_add;
                let prev_bar = self.compositor.hover_bar;
                let prev_home = self.compositor.hover_home;
                let prev_reload = self.compositor.hover_reload;
                self.compositor
                    .on_cursor_move(position.x as f32, position.y as f32, vw);
                if (self.compositor.hover_tab != prev_hover
                    || self.compositor.hover_close != prev_close
                    || self.compositor.hover_add != prev_add
                    || self.compositor.hover_bar != prev_bar
                    || self.compositor.hover_home != prev_home
                    || self.compositor.hover_reload != prev_reload)
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (vw, _) = self.viewport_size();
                let [x, y] = self.compositor.cursor_pos;
                match self.compositor.on_click(x, y, vw) {
                    ClickAction::AddTab(idx) => {
                        self.navigate_tab(idx, DEFAULT_URL);
                        self.scheduler.on_user_input(now);
                    }
                    ClickAction::CloseTab => {
                        let idx = self.compositor.active_tab;
                        self.navigate_tab(idx, DEFAULT_URL);
                        self.scheduler.on_user_input(now);
                    }
                    ClickAction::SwitchTab(_) | ClickAction::FocusAddressBar => {
                        self.sync_title();
                        self.scheduler.on_user_input(now);
                    }
                    ClickAction::Reload => {
                        let idx = self.compositor.active_tab;
                        let url = self.compositor.active_url().to_owned();
                        self.navigate_tab(idx, &url);
                        self.scheduler.on_user_input(now);
                    }
                    ClickAction::GoHome => {
                        let idx = self.compositor.active_tab;
                        self.navigate_tab(idx, DEFAULT_URL);
                        self.scheduler.on_user_input(now);
                    }
                    ClickAction::None => {
                        self.sync_title();
                    }
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        state: ElementState::Pressed,
                        physical_key,
                        ref text,
                        ..
                    },
                ..
            } => {
                if self.compositor.address_focused {
                    match physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            self.compositor.address_focused = false;
                            self.compositor.sync_address_to_active();
                            self.sync_title();
                        }
                        PhysicalKey::Code(KeyCode::Backspace) => {
                            self.compositor.backspace_address_text();
                            self.sync_title();
                        }
                        PhysicalKey::Code(KeyCode::Enter) => {
                            if let Some((idx, raw_target)) = self.compositor.commit_address_bar() {
    match resolve_intent(&raw_target) {
        IntentRoute::Navigate(url) => {
            if let Some(tab) = self.compositor.tabs.get_mut(idx) {
                tab.url = url.clone();
            }
            self.navigate_tab(idx, &url);
        }
        IntentRoute::CommandHome => {
            if let Some(tab) = self.compositor.tabs.get_mut(idx) {
                tab.url = DEFAULT_URL.to_owned();
            }
            self.navigate_tab(idx, DEFAULT_URL);
        }
        IntentRoute::CommandClearInactive => {
            self.compositor.clear_inactive_tabs();
            self.sync_title();
        }
        IntentRoute::CommandStats => {
            let total = self.compositor.tabs.len();
            let active = self.compositor.active_tab + 1;
            if let Some(window) = &self.window {
                let _ = window.set_title(&format!("Nova Stats | Tab {active}/{total} | FPS {:?}", self.scheduler.state));
            }
        }
    }
}
                        }
                        _ => {
                            if let Some(t) = text
                                && !t.chars().any(|c| c.is_control())
                            {
                                self.compositor.append_address_text(t);
                                self.sync_title();
                            }
                        }
                    }
                    self.scheduler.on_user_input(now);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                }

                match physical_key {
                    PhysicalKey::Code(KeyCode::Slash) => {
                        self.compositor.focus_address_bar();
                        self.sync_title();
                    }
                    PhysicalKey::Code(KeyCode::KeyT) | PhysicalKey::Code(KeyCode::KeyN) => {
                        let idx = self.compositor.add_tab(Some(DEFAULT_URL));
                        self.navigate_tab(idx, DEFAULT_URL);
                    }
                    PhysicalKey::Code(KeyCode::KeyW) => {
                        let cur = self.compositor.active_tab;
                        self.compositor.close_tab(cur);
                        let idx = self.compositor.active_tab;
                        self.navigate_tab(idx, DEFAULT_URL);
                    }
                    PhysicalKey::Code(KeyCode::KeyR) => {
                        let idx = self.compositor.active_tab;
                        let url = self.compositor.active_url().to_owned();
                        self.navigate_tab(idx, &url);
                    }
                    _ => return,
                }
                self.scheduler.on_user_input(now);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.scheduler.on_focus(focused, now);
                if focused {
                    self.last_frame = now;
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::Occluded(occluded) => {
                self.scheduler.on_occluded(occluded, self.focused, now);
                if !occluded {
                    self.last_frame = now;
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::Resized(new_size) => {
                self.scheduler.on_user_input(now);
                if let Some(gpu) = &mut self.gpu
                    && new_size.width > 0
                    && new_size.height > 0
                {
                    gpu.config.width = new_size.width;
                    gpu.config.height = new_size.height;
                    gpu.surface.configure(&gpu.device, &gpu.config);

                    let screen_uniform = ScreenUniform {
                        viewport_size: [new_size.width as f32, new_size.height as f32],
                        _pad: [0.0, 0.0],
                    };
                    gpu.queue.write_buffer(
                        &gpu.screen_buffer,
                        0,
                        bytemuck::bytes_of(&screen_uniform),
                    );
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.scheduler.on_user_input(now);
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 44.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                };
                self.compositor.on_scroll(y);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.poll_net_events();
                self.scheduler.poll_freeze(now);
                let fps = self.scheduler.state.target_fps();
                if fps == 0 {
                    return;
                }

                let dt = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                self.last_render = now;

                let (vw, vh) = self.viewport_size();
                self.compositor.tick(dt, fps, vw, vh);

                if let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) {
                    let instances = self.compositor.build_ui_instances(vw, vh);

                    if !instances.is_empty() {
                        if gpu.instance_buffer.is_none() || instances.len() > gpu.instance_capacity {
                            let cap = instances
                                .len()
                                .max(BASE_INSTANCE_CAPACITY)
                                .next_power_of_two();
                            if let Some(old) = gpu.instance_buffer.take() {
                                old.destroy();
                            }
                            gpu.instance_capacity = cap;
                            gpu.instance_buffer = Some(gpu.device.create_buffer(
                                &wgpu::BufferDescriptor {
                                    label: None,
                                    size: (cap * std::mem::size_of::<RectInstance>()) as u64,
                                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                                    mapped_at_creation: false,
                                },
                            ));
                        }
                        if let Some(buf) = &gpu.instance_buffer {
                            gpu.queue
                                .write_buffer(buf, 0, bytemuck::cast_slice(&instances));
                        }
                    }

                    let (surface_texture, needs_reconfigure) =
                        match gpu.surface.get_current_texture() {
                            wgpu::CurrentSurfaceTexture::Success(tex) => (tex, false),
                            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => (tex, true),
                            wgpu::CurrentSurfaceTexture::Outdated
                            | wgpu::CurrentSurfaceTexture::Lost => {
                                gpu.surface.configure(&gpu.device, &gpu.config);
                                window.request_redraw();
                                return;
                            }
                            wgpu::CurrentSurfaceTexture::Timeout
                            | wgpu::CurrentSurfaceTexture::Occluded
                            | wgpu::CurrentSurfaceTexture::Validation => {
                                window.request_redraw();
                                return;
                            }
                        };

                    let view = surface_texture
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());
                    let mut encoder = gpu
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

                    {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: None,
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: 0.05,
                                        g: 0.06,
                                        b: 0.09,
                                        a: 1.0,
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            })],
                            depth_stencil_attachment: None,
                            timestamp_writes: None,
                            occlusion_query_set: None,
                            multiview_mask: None,
                        });

                        if !instances.is_empty()
                            && let Some(buf) = &gpu.instance_buffer
                        {
                            pass.set_pipeline(&gpu.ui_pipeline);
                            pass.set_bind_group(0, &gpu.screen_bind_group, &[]);
                            pass.set_vertex_buffer(0, buf.slice(..));
                            pass.draw(0..6, 0..instances.len() as u32);
                        }
                    }

                    gpu.queue.submit(std::iter::once(encoder.finish()));
                    window.pre_present_notify();
                    gpu.queue.present(surface_texture);

                    if needs_reconfigure {
                        gpu.surface.configure(&gpu.device, &gpu.config);
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("failed to create event loop");
    let mut app = NovaApp::default();
    event_loop.run_app(&mut app).expect("app run failed");
}
