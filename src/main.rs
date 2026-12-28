#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod compositor;
mod net;
mod scheduler;

use compositor::{ClickAction, CloseResult, Compositor, GOOGLE_HOME, GlyphInstance, RectInstance, build_ascii_atlas_r8};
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

const BASE_RECT_CAP: usize = 64;
const BASE_GLYPH_CAP: usize = 512;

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
    rect_pipeline: wgpu::RenderPipeline,
    glyph_pipeline: wgpu::RenderPipeline,
    screen_buffer: wgpu::Buffer,
    screen_bind_group: wgpu::BindGroup,
    font_bind_group: wgpu::BindGroup,
    rect_buffer: Option<wgpu::Buffer>,
    rect_cap: usize,
    glyph_buffer: Option<wgpu::Buffer>,
    glyph_cap: usize,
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
            let total = self.compositor.open_tab_count();
            let active_idx = self.compositor.tabs.iter().filter(|t| !t.closing).position(|t| t.id == self.compositor.active_tab_id).map(|i| i + 1).unwrap_or(1);
            let addr = if self.compositor.url_focused { format!("{}|", self.compositor.url_input) } else { self.compositor.current_tab_url().to_owned() };
            let _ = window.set_title(&format!("Nova [{active_idx}/{total}] - {addr}"));
        }
    }

    fn poll_net_events(&mut self) {
        let now = Instant::now();
        let mut updated = false;
        while let Ok(ev) = self.net.event_rx.try_recv() {
            updated = true;
            match ev {
                NetEvent::Loaded(summary) => {
                    if let Some(tab) = self.compositor.tabs.get(summary.tab_index) {
                        let id = tab.id;
                        self.compositor.set_tab_title(id, format!("{} ({})", tab.url.trim_start_matches("https://").split('/').next().unwrap_or("GOOGLE"), summary.status));
                    }
                    self.sync_title();
                }
                NetEvent::Error { tab_index, .. } => {
                    if let Some(tab) = self.compositor.tabs.get(tab_index) {
                        self.compositor.set_tab_error(tab.id);
                    }
                    self.sync_title();
                }
            }
        }
        if updated {
            self.scheduler.on_user_input(now);
            if let Some(w) = &self.window { w.request_redraw(); }
        }
    }

    fn navigate_tab_id(&mut self, id: u64, url: &str, now: Instant) {
        self.compositor.set_tab_loading(id, now);
        if let Some(idx) = self.compositor.tabs.iter().position(|t| t.id == id) {
            self.net.navigate(idx, url);
        }
        self.sync_title();
    }

    fn viewport_size(&self) -> (f32, f32) {
        if let Some(gpu) = &self.gpu { (gpu.config.width as f32, gpu.config.height as f32) }
        else if let Some(w) = &self.window { let s = w.inner_size(); (s.width.max(1) as f32, s.height.max(1) as f32) }
        else { (1200.0, 800.0) }
    }
}

impl ApplicationHandler for NovaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("Nova [1/1] - https://www.google.com")
                .with_inner_size(winit::dpi::LogicalSize::new(1200.0, 800.0));
            let window = Arc::new(event_loop.create_window(attrs).expect("window"));
            window.set_ime_allowed(true);

            let size = window.inner_size();
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let surface = instance.create_surface(window.clone()).expect("surface");
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })).expect("adapter");
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");

            let caps = surface.get_capabilities(&adapter);
            let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb)).unwrap_or(caps.formats[0]);
            let width = size.width.max(1);
            let height = size.height.max(1);
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format, width, height,
                present_mode: wgpu::PresentMode::AutoVsync, alpha_mode: caps.alpha_modes[0],
                view_formats: vec![], desired_maximum_frame_latency: 2, color_space: wgpu::SurfaceColorSpace::Auto,
            };
            surface.configure(&device, &config);

            let screen_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&ScreenUniform { viewport_size: [width as f32, height as f32], _pad: [0.0, 0.0] }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0, visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                }],
            });
            let screen_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None, layout: &screen_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen_buffer.as_entire_binding() }],
            });

            let (fw, fh, fdata) = build_ascii_atlas_r8();
            let font_tex = device.create_texture_with_data(&queue, &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: fw, height: fh, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2), view_formats: &[],
            }, wgpu::util::TextureDataOrder::LayerMajor, &fdata);
            let font_view = font_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let font_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, ..Default::default()
            });
            let font_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[
                    wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                    wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                ],
            });
            let font_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None, layout: &font_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&font_view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&font_sampler) },
                ],
            });

            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None, bind_group_layouts: &[Some(&screen_layout), Some(&font_layout)], immediate_size: 0,
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None, source: wgpu::ShaderSource::Wgsl(include_str!("compositor/ui.wgsl").into()),
            });

            let rect_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None, layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader, entry_point: Some("vs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<RectInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &[
                            wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 8, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 16, shader_location: 2, format: wgpu::VertexFormat::Float32 },
                            wgpu::VertexAttribute { offset: 24, shader_location: 3, format: wgpu::VertexFormat::Float32x4 },
                        ],
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader, entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
                depth_stencil: None, multisample: wgpu::MultisampleState::default(), multiview_mask: None, cache: None,
            });

            let glyph_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None, layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader, entry_point: Some("vs_glyph"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GlyphInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &[
                            wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 8, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 16, shader_location: 2, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 24, shader_location: 3, format: wgpu::VertexFormat::Float32x2 },
                            wgpu::VertexAttribute { offset: 32, shader_location: 4, format: wgpu::VertexFormat::Float32x4 },
                        ],
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader, entry_point: Some("fs_glyph"),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
                depth_stencil: None, multisample: wgpu::MultisampleState::default(), multiview_mask: None, cache: None,
            });

            let rect_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: None, size: (BASE_RECT_CAP * std::mem::size_of::<RectInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }));
            let glyph_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: None, size: (BASE_GLYPH_CAP * std::mem::size_of::<GlyphInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }));

            self.window = Some(window);
            self.gpu = Some(GpuState {
                surface, device, queue, config, rect_pipeline, glyph_pipeline,
                screen_buffer, screen_bind_group, font_bind_group,
                rect_buffer, rect_cap: BASE_RECT_CAP, glyph_buffer, glyph_cap: BASE_GLYPH_CAP,
            });
        }

        if !self.initial_nav_sent {
            self.initial_nav_sent = true;
            let now = Instant::now();
            self.navigate_tab_id(self.compositor.active_tab_id, GOOGLE_HOME, now);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_net_events();
        let now = Instant::now();
        let froze_now = self.scheduler.poll_freeze(now);
        if froze_now || self.scheduler.state == TabState::Frozen {
            if let Some(gpu) = &mut self.gpu {
                if let Some(b) = gpu.rect_buffer.take() { b.destroy(); gpu.rect_cap = 0; }
                if let Some(b) = gpu.glyph_buffer.take() { b.destroy(); gpu.glyph_cap = 0; }
            }
        }
        let animating = self.compositor.is_animating() || matches!(self.scheduler.state, TabState::Active);
        match self.scheduler.next_wake(now, self.last_render, animating) {
            WakeSchedule::WaitForever => event_loop.set_control_flow(ControlFlow::Wait),
            WakeSchedule::WaitUntil(deadline) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                if !froze_now && self.scheduler.state != TabState::Frozen && deadline <= now
                    && let Some(w) = &self.window { w.request_redraw(); }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let now = Instant::now();
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.compositor.push_url_text(&text) {
                    self.sync_title();
                    self.scheduler.on_user_input(now);
                    if let Some(w) = &self.window { w.request_redraw(); }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (vw, _) = self.viewport_size();
                if self.compositor.on_cursor_move(position.x as f32, position.y as f32, vw)
                    && let Some(w) = &self.window { w.request_redraw(); }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let (vw, _) = self.viewport_size();
                let [x, y] = self.compositor.cursor_pos;
                match self.compositor.on_click(x, y, vw) {
                    ClickAction::NewTab => {
                        let id = self.compositor.add_tab(GOOGLE_HOME, "Google", now);
                        self.navigate_tab_id(id, GOOGLE_HOME, now);
                    }
                    ClickAction::TabClose(cid) => {
                        if let CloseResult::ResetLastTab(id) = self.compositor.request_close_tab(cid, now) {
                            self.navigate_tab_id(id, GOOGLE_HOME, now);
                        }
                        self.sync_title();
                    }
                    ClickAction::TabSwitched(tid) => {
                        self.compositor.select_tab(tid, now);
                        self.sync_title();
                    }
                    ClickAction::UrlBarFocused | ClickAction::None => self.sync_title(),
                }
                self.scheduler.on_user_input(now);
                if let Some(w) = &self.window { w.request_redraw(); }
            }
            WindowEvent::KeyboardInput { event: KeyEvent { state: ElementState::Pressed, physical_key, ref text, .. }, .. } => {
                if self.compositor.url_focused {
                    match physical_key {
                        PhysicalKey::Code(KeyCode::Escape) => {
                            self.compositor.focus_url_bar(false);
                            if let Some(t) = self.compositor.active_tab() { self.compositor.url_input = t.url.clone(); }
                            self.sync_title();
                        }
                        PhysicalKey::Code(KeyCode::Backspace) => { self.compositor.backspace_url(); self.sync_title(); }
                        PhysicalKey::Code(KeyCode::Enter) => {
                            if let Some((id, url)) = self.compositor.commit_url_input(now) {
                                self.navigate_tab_id(id, &url, now);
                            }
                        }
                        _ => if let Some(t) = text && !t.chars().any(|c| c.is_control()) {
                            self.compositor.push_url_text(t);
                            self.sync_title();
                        }
                    }
                } else {
                    match physical_key {
                        PhysicalKey::Code(KeyCode::Slash) => { self.compositor.focus_url_bar(true); self.sync_title(); }
                        PhysicalKey::Code(KeyCode::KeyT) | PhysicalKey::Code(KeyCode::KeyN) => {
                            let id = self.compositor.add_tab(GOOGLE_HOME, "Google", now);
                            self.navigate_tab_id(id, GOOGLE_HOME, now);
                        }
                        PhysicalKey::Code(KeyCode::KeyW) => {
                            let cur = self.compositor.active_tab_id;
                            if let CloseResult::ResetLastTab(id) = self.compositor.request_close_tab(cur, now) {
                                self.navigate_tab_id(id, GOOGLE_HOME, now);
                            }
                            self.sync_title();
                        }
                        PhysicalKey::Code(KeyCode::KeyR) => {
                            let id = self.compositor.active_tab_id;
                            let url = self.compositor.current_tab_url().to_owned();
                            self.navigate_tab_id(id, &url, now);
                        }
                        _ => return,
                    }
                }
                self.scheduler.on_user_input(now);
                if let Some(w) = &self.window { w.request_redraw(); }
            }
            WindowEvent::Focused(f) => {
                self.focused = f; self.scheduler.on_focus(f, now);
                if f { self.last_frame = now; if let Some(w) = &self.window { w.request_redraw(); } }
            }
            WindowEvent::Occluded(occ) => {
                self.scheduler.on_occluded(occ, self.focused, now);
                if !occ { self.last_frame = now; if let Some(w) = &self.window { w.request_redraw(); } }
            }
            WindowEvent::Resized(ns) => {
                self.scheduler.on_user_input(now);
                if let Some(gpu) = &mut self.gpu && ns.width > 0 && ns.height > 0 {
                    gpu.config.width = ns.width; gpu.config.height = ns.height;
                    gpu.surface.configure(&gpu.device, &gpu.config);
                    gpu.queue.write_buffer(&gpu.screen_buffer, 0, bytemuck::bytes_of(&ScreenUniform { viewport_size: [ns.width as f32, ns.height as f32], _pad: [0.0, 0.0] }));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.scheduler.on_user_input(now);
                let _ = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 44.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                };
                if let Some(w) = &self.window { w.request_redraw(); }
            }
            WindowEvent::RedrawRequested => {
                self.poll_net_events();
                self.scheduler.poll_freeze(now);
                let fps = self.scheduler.state.target_fps();
                if fps == 0 { return; }
                let dt = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                self.last_render = now;

                let (vw, vh) = self.viewport_size();
                self.compositor.tick(dt, fps, vw, now);
                let live_count = self.compositor.open_tab_count();

                if let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) {
                    let rects = self.compositor.build_ui_instances(vw, live_count).to_vec();
                    let glyphs = self.compositor.build_glyph_instances(vw, live_count).to_vec();

                    if !rects.is_empty() {
                        if gpu.rect_buffer.is_none() || rects.len() > gpu.rect_cap {
                            let cap = rects.len().max(BASE_RECT_CAP).next_power_of_two();
                            if let Some(old) = gpu.rect_buffer.take() { old.destroy(); }
                            gpu.rect_cap = cap;
                            gpu.rect_buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                                label: None, size: (cap * std::mem::size_of::<RectInstance>()) as u64,
                                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
                            }));
                        }
                        if let Some(buf) = &gpu.rect_buffer { gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(&rects)); }
                    }
                    if !glyphs.is_empty() {
                        if gpu.glyph_buffer.is_none() || glyphs.len() > gpu.glyph_cap {
                            let cap = glyphs.len().max(BASE_GLYPH_CAP).next_power_of_two();
                            if let Some(old) = gpu.glyph_buffer.take() { old.destroy(); }
                            gpu.glyph_cap = cap;
                            gpu.glyph_buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                                label: None, size: (cap * std::mem::size_of::<GlyphInstance>()) as u64,
                                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
                            }));
                        }
                        if let Some(buf) = &gpu.glyph_buffer { gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(&glyphs)); }
                    }

                    let (tex, needs_reconf) = match gpu.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(t) => (t, false),
                        wgpu::CurrentSurfaceTexture::Suboptimal(t) => (t, true),
                        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                            gpu.surface.configure(&gpu.device, &gpu.config); window.request_redraw(); return;
                        }
                        _ => { window.request_redraw(); return; }
                    };

                    let view = tex.texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                    {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: None,
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view, resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.06, g: 0.07, b: 0.10, a: 1.0 }),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            })],
                            depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                        });
                        if !rects.is_empty() && let Some(buf) = &gpu.rect_buffer {
                            pass.set_pipeline(&gpu.rect_pipeline);
                            pass.set_bind_group(0, &gpu.screen_bind_group, &[]);
                            pass.set_bind_group(1, &gpu.font_bind_group, &[]);
                            pass.set_vertex_buffer(0, buf.slice(..));
                            pass.draw(0..6, 0..rects.len() as u32);
                        }
                        if !glyphs.is_empty() && let Some(buf) = &gpu.glyph_buffer {
                            pass.set_pipeline(&gpu.glyph_pipeline);
                            pass.set_bind_group(0, &gpu.screen_bind_group, &[]);
                            pass.set_bind_group(1, &gpu.font_bind_group, &[]);
                            pass.set_vertex_buffer(0, buf.slice(..));
                            pass.draw(0..6, 0..glyphs.len() as u32);
                        }
                    }
                    let _ = vh;
                    gpu.queue.submit(std::iter::once(encoder.finish()));
                    window.pre_present_notify();
                    gpu.queue.present(tex);
                    if needs_reconf { gpu.surface.configure(&gpu.device, &gpu.config); }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    let mut app = NovaApp::default();
    event_loop.run_app(&mut app).expect("run app");
}