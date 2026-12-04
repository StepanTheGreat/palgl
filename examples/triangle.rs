use palgl::{BUFFER_USAGE_COPY_DST, BUFFER_USAGE_INDEX, BUFFER_USAGE_VERTEX, COLOR_WRITES_ALL};
use winit::application::ApplicationHandler;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use bytemuck::{Pod, Zeroable};

const SHADER: &str = "
// Vertex shader

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(vert: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    out.color = vert.color;
    out.position = vec4<f32>(vert.position, 0.0, 1.0);
    
    return out;
}

// Fragment shader

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
";


const VERTICES: &[Vertex] = &[
    Vertex::new([0.0, 0.5], [1.0, 0.0, 0.0, 1.0]),
    Vertex::new([0.5, -0.5], [0.0, 1.0, 0.0, 1.0]),
    Vertex::new([-0.5, -0.5], [0.0, 0.0, 1.0, 1.0]),
];

const INDICES: &[u32] = &[0, 1, 2];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Vertex {
    pos: [f32; 2],
    rgba: [f32; 4]
}

impl Vertex {
    pub const fn new(pos: [f32; 2], rgba: [f32; 4]) -> Self {
        Self {
            pos,
            rgba
        }
    }
}

struct MyApp {
    ctx: palgl::PalCtx,
    rpass_builder: palgl::RenderPassBuilder,
    
    pipeline_layout: palgl::PipelineLayoutId,
    pipeline: palgl::RPipelineId,
    shader: palgl::ShaderId,

    vbo: palgl::BufferId,
    ibo: palgl::BufferId
}

impl MyApp {
    fn new(window: &winit::window::Window) -> Self {
        let raw_display_handle = Some(window.display_handle().unwrap().as_raw().into());
        let raw_window_handle = window.window_handle().unwrap().as_raw().into();

        let conf = palgl::PalCtxConfig {
            init_width: window.inner_size().width,
            init_height: window.inner_size().height,
            required_features: wgpu::Features::BGRA8UNORM_STORAGE,
            ..Default::default()
        };

        let mut ctx = unsafe { palgl::new_palgl_ctx(palgl::SurfaceHandles { raw_display_handle, raw_window_handle }, &conf) };
        let rpass_builder = palgl::RenderPassBuilder::new();

        let vbl = {
            let mut vbl = palgl::VertexBufferLayout::new();

            vbl.push_slot_vertex_buffer(size_of::<Vertex>() as u64, palgl::VertexStepMode::Vertex);
            vbl.push_vertex_attribute(palgl::VertexFormat::Float32x2, 0, 0);
            vbl.push_vertex_attribute(palgl::VertexFormat::Float32x4, size_of::<[f32; 2]>() as u64, 1);

            vbl
        };
        
        let pipeline_layout = ctx.new_pipeline_layout(&[]);

        let shader = ctx.new_shader(SHADER);

        let pipeline = {
            let mut rpc = palgl::RenderPipelineConfig::new();
            rpc.set_primitive_state(palgl::PrimitiveTopology::TriangleList, palgl::FrontFace::Ccw, palgl::PolygonMode::Fill, None);
            rpc.push_color_target(ctx.get_surface_texture_format(), Some(palgl::BlendState::Replace), COLOR_WRITES_ALL);
            
            ctx.new_render_pipeline(shader, pipeline_layout, &vbl, &rpc)
        }.unwrap();

        let vbo = ctx.new_buffer_data(bytemuck::cast_slice(VERTICES), BUFFER_USAGE_COPY_DST | BUFFER_USAGE_VERTEX);
        let ibo = ctx.new_buffer_data(bytemuck::cast_slice(INDICES), BUFFER_USAGE_COPY_DST | BUFFER_USAGE_INDEX);

        Self {
            ctx,
            rpass_builder,
            pipeline,
            pipeline_layout,
            shader,

            vbo,
            ibo
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.ctx.resize_surface(width, height);
    }

    fn draw(&mut self) {

        self.rpass_builder.clear();
        let surf_texture = self.ctx.get_surface_texture();
        self.rpass_builder.set_color_op(Some(&[0.0, 0.0, 0.0, 1.0]), palgl::StoreOp::Store);
        self.rpass_builder.push_color_attachment(&self.ctx, surf_texture);

        self.ctx.rpass_begin(&mut self.rpass_builder);

        self.ctx.rpass_set_pipeline(self.pipeline);
        self.ctx.rpass_set_vertex_buffer(0, self.vbo);
        self.ctx.rpass_set_index_buffer(self.ibo, palgl::IndexFormat::Uint32);

        self.ctx.rpass_draw_indexed(0, INDICES.len() as u32, 0, 0, 1);

        self.ctx.rpass_end();

        self.ctx.commit_frame();
    }
}

#[derive(Default)]
struct WinitApp {
    window: Option<winit::window::Window>,
    app: Option<MyApp>
}

impl ApplicationHandler for WinitApp {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window = event_loop.create_window(
            winit::window::WindowAttributes::default()
                .with_title("Triangle")
        ).unwrap();
        self.app = Some(MyApp::new(&window));
        self.window = Some(window);
    }
    
    fn window_event(
        &mut self,
        eloop: &winit::event_loop::ActiveEventLoop,
        _: winit::window::WindowId,
        event: winit::event::WindowEvent,
    )
    {
        match event {
            winit::event::WindowEvent::RedrawRequested => {
                if let Some(app) = self.app.as_mut() {
                    app.draw();
                }

                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            },
            winit::event::WindowEvent::Resized(new_size) => {
                if let Some(app) = self.app.as_mut() {
                    app.resize(new_size.width, new_size.height);
                }
            }
            winit::event::WindowEvent::CloseRequested => eloop.exit(),
            _ => {}
        }
    }
}

fn main() {
    let eloop = winit::event_loop::EventLoopBuilder::default()
        .build()
        .unwrap();

    eloop.set_control_flow(winit::event_loop::ControlFlow::Poll);

    let _ = eloop.run_app(&mut WinitApp::default());
}