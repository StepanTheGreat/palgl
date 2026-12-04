use core::f32;

use glam::{Vec3, vec3};
use palgl::{BUFFER_USAGE_COPY_DST, BUFFER_USAGE_INDEX, BUFFER_USAGE_VERTEX, COLOR_WRITES_ALL, TEXTURE_USAGE_RENDER_ATTACHMENT};
use winit::application::ApplicationHandler;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use bytemuck::{Pod, Zeroable};

const TEXTURE_WIDTH: u32 = 3;
const TEXTURE_HEIGHT: u32 = 3;
const TEXTURE_BYTES: &[u8; (3*3)*4] = &[
    255, 255, 255, 255,         255, 0,   0,   255,     255, 255, 0,   255,
    0,   255, 0,   255,         0,   0,   255, 255,     255, 0,   255, 255,
    0,   255, 255, 255,         40,  40,  40,  255,     127, 127, 0,   255,
];

const DIST_FROM_CUBE: f32 = 1.5;
const ROT_SPEED: f32 = 0.01;
const Y: f32 = 0.75;

const SHADER: &str = "
// Vertex shader

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(2)
var<uniform> camera: mat4x4<f32>;

@vertex
fn vs_main(vert: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    out.uv = vert.uv;
    out.position = camera * vec4<f32>(vert.position, 1.0);
    
    return out;
}

// Fragment shader

@group(0) @binding(0)
var s_color: sampler;

@group(0) @binding(1)
var t_color: texture_2d<f32>;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(t_color, s_color, in.uv);
}
";

const VERTICES: &[Vertex] = &[
    
    // front
    Vertex::new([-0.5,  0.5, -0.5], [0.0, 0.0]), // top-left
    Vertex::new([ 0.5,  0.5, -0.5], [1.0, 0.0]), // top-rght
    Vertex::new([-0.5, -0.5, -0.5], [0.0, 1.0]), // bot-left
    Vertex::new([ 0.5, -0.5, -0.5], [1.0, 1.0]), // bot-rght

    // back
    Vertex::new([-0.5,  0.5,  0.5], [0.0, 0.0]), // top-left
    Vertex::new([ 0.5,  0.5,  0.5], [1.0, 0.0]), // top-rght
    Vertex::new([-0.5, -0.5,  0.5], [0.0, 1.0]), // bot-left
    Vertex::new([ 0.5, -0.5,  0.5], [1.0, 1.0]), // bot-rght

    // left
    Vertex::new([-0.5,  0.5,  0.5], [0.0, 0.0]), // top-left
    Vertex::new([-0.5,  0.5, -0.5], [1.0, 0.0]), // top-rght
    Vertex::new([-0.5, -0.5,  0.5], [0.0, 1.0]), // bot-left
    Vertex::new([-0.5, -0.5, -0.5], [1.0, 1.0]), // bot-rght

    // right
    Vertex::new([ 0.5,  0.5,  0.5], [0.0, 0.0]), // top-left
    Vertex::new([ 0.5,  0.5, -0.5], [1.0, 0.0]), // top-rght
    Vertex::new([ 0.5, -0.5,  0.5], [0.0, 1.0]), // bot-left
    Vertex::new([ 0.5, -0.5, -0.5], [1.0, 1.0]), // bot-rght

    // top
    Vertex::new([-0.5, 0.5, -0.5], [0.0, 0.0]), // top-left
    Vertex::new([ 0.5, 0.5, -0.5], [1.0, 0.0]), // top-rght
    Vertex::new([-0.5, 0.5,  0.5], [0.0, 1.0]), // bot-left
    Vertex::new([ 0.5, 0.5,  0.5], [1.0, 1.0]), // bot-rght
];

const INDICES: &[u32] = &[
    // front
    0, 1, 2, 1, 3, 2,

    // back
    4, 5, 6, 5, 7, 6,

    // left
    8, 9, 10, 9, 11, 10,

    // right
    12, 13, 14, 13, 14, 15,

    // top
    16, 17, 18, 17, 18, 19
];

type Camera = [f32; 4*4];

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2]
}

impl Vertex {
    pub const fn new(pos: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            pos,
            uv
        }
    }
}

struct MyApp {
    ctx: palgl::PalCtx,
    rpass_builder: palgl::RenderPassBuilder,
    
    pipeline_layout: palgl::PipelineLayoutId,
    pipeline: palgl::RPipelineId,
    shader: palgl::ShaderId,

    bg_layout: palgl::BindGroupLayoutId,
    bg_builder: palgl::BindGroupBuilder,

    vbo: palgl::BufferId,
    ibo: palgl::BufferId,
    camera_ubo: palgl::BufferId,
    sampler: palgl::SamplerId,
    texture: palgl::TextureId,

    depth: palgl::TextureId,

    camera: glam::Mat4,
    projection: glam::Mat4,
    angle: f32
}

impl MyApp {
    fn new(window: &winit::window::Window) -> Self {
        let raw_display_handle = Some(window.display_handle().unwrap().as_raw().into());
        let raw_window_handle = window.window_handle().unwrap().as_raw().into();

        let (w, h) = (window.inner_size().width, window.inner_size().height);

        let conf = palgl::PalCtxConfig {
            init_width: w,
            init_height: h,
            required_features: wgpu::Features::BGRA8UNORM_STORAGE,
            ..Default::default()
        };

        let mut ctx = unsafe { palgl::new_palgl_ctx(palgl::SurfaceHandles { raw_display_handle, raw_window_handle }, &conf) };
        let rpass_builder = palgl::RenderPassBuilder::new();

        let vbl = {
            let mut vbl = palgl::VertexBufferLayout::new();

            vbl.push_slot_vertex_buffer(size_of::<Vertex>() as u64, palgl::VertexStepMode::Vertex);
            vbl.push_vertex_attribute(palgl::VertexFormat::Float32x3, 0, 0);
            vbl.push_vertex_attribute(palgl::VertexFormat::Float32x2, size_of::<[f32; 3]>() as u64, 1);

            vbl
        };

        let bg_layout = {
            let mut layout = palgl::BindGroupLayoutBuilder::new();
        
            // Sampler at slot 0
            layout.set_binding_type_sampler(palgl::SamplerBindingType::Filtering);
            layout.push_layout(0, palgl::SHADER_STAGES_FRAGMENT, None);

            // Texture at slot 1
            layout.set_binding_type_texture(palgl::TextureSampleType::FloatFilterable, palgl::TextureViewDimension::D2, false);
            layout.push_layout(1, palgl::SHADER_STAGES_FRAGMENT, None);

            // Buffer at slot 2
            layout.set_binding_type_buffer(palgl::BufferBindingType::Uniform, false);
            layout.push_layout(2, palgl::SHADER_STAGES_VERTEX, None);

            ctx.new_bind_group_layout(&layout)
        };
        
        let pipeline_layout = ctx.new_pipeline_layout(&[bg_layout]);

        let shader = ctx.new_shader(SHADER);

        let pipeline = {
            let mut rpc = palgl::RenderPipelineConfig::new();
            rpc.set_primitive_state(palgl::PrimitiveTopology::TriangleList, palgl::FrontFace::Cw, palgl::PolygonMode::Fill, None);
            rpc.push_color_target(ctx.get_surface_texture_format(), Some(palgl::BlendState::Replace), COLOR_WRITES_ALL);

            // We'll add depth
            rpc.set_depth_stencil_state(
                palgl::TextureFormat::Depth32Float, 
                Some(palgl::DepthWriteEnabled::True), 
                Some(palgl::CompareFunction::Less)
            );

            ctx.new_render_pipeline(shader, pipeline_layout, &vbl, &rpc)
        }.unwrap();

        let vbo = ctx.new_buffer_data(bytemuck::cast_slice(VERTICES), BUFFER_USAGE_COPY_DST | BUFFER_USAGE_VERTEX);
        let ibo = ctx.new_buffer_data(bytemuck::cast_slice(INDICES), BUFFER_USAGE_COPY_DST | BUFFER_USAGE_INDEX);

        let texture = ctx.new_texture2d(
            (TEXTURE_WIDTH, TEXTURE_HEIGHT), 
            None, 
            None, 
            palgl::TextureFormat::Rgba8Unorm, 
            palgl::TEXTURE_USAGE_COPY_DST | palgl::TEXTURE_USAGE_TEXTURE_BINDING
        );

        ctx.write_texture_full(texture, TEXTURE_BYTES, None, None);

        let depth = ctx.new_texture2d(
            (w, h), 
            None, 
            None, 
            palgl::TextureFormat::Depth32Float,
            TEXTURE_USAGE_RENDER_ATTACHMENT 
        );

        let sampler = ctx.new_sampler_simple(
            palgl::AddressMode::ClampToEdge, 
            palgl::FilterMode::Nearest, 
            palgl::MipmapFilterMode::Nearest
        );

        let camera_ubo = ctx.new_buffer(
            size_of::<Camera>() as u64, 
            palgl::BUFFER_USAGE_COPY_DST | palgl::BUFFER_USAGE_UNIFORM, 
            false
        );

        let projection = glam::camera::rh::proj::directx::perspective(
            f32::consts::PI/2.0, 
            w as f32 / h as f32, 
            0.1, 
        -1.0
        );

        let camera = glam::camera::rh::view::look_at_mat4(vec3(4.0, Y, -2.0), Vec3::ZERO, Vec3::Y);

        ctx.write_buffer(camera_ubo, 0, &Self::serialize_cam(camera, projection));

        let bg_builder = palgl::BindGroupBuilder::new();

        Self {
            ctx,
            rpass_builder,
            pipeline,
            pipeline_layout,
            shader,

            vbo,
            ibo,
            texture,
            sampler,
            camera_ubo,
            bg_layout,
            bg_builder,

            depth,

            camera,
            projection,
            angle: 0.0
        }
    }

    fn serialize_cam(camera: glam::Mat4, projection: glam::Mat4) -> [u8; 64] {
        let arr = (projection * camera).to_cols_array();
        
        let arr: [u8; 16*size_of::<f32>()] = unsafe { std::mem::transmute(arr) };

        arr
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.projection = glam::camera::rh::proj::directx::perspective(
            f32::consts::PI/2.0, 
            width as f32 / height as f32, 
            0.1, 
        -1.0
        );

        // Recreate our depth buffer
        self.ctx.free_texture(self.depth);
        self.depth = self.ctx.new_texture2d(
            (width, height), 
            None, 
            None, 
            palgl::TextureFormat::Depth32Float,
            TEXTURE_USAGE_RENDER_ATTACHMENT 
        );

        self.ctx.resize_surface(width, height);
        
    }

    fn draw(&mut self) {

        self.angle = (self.angle + ROT_SPEED) % (f32::consts::PI * 2.0);

        self.camera = glam::camera::rh::view::look_at_mat4(
            vec3(self.angle.cos() * DIST_FROM_CUBE, Y, self.angle.sin() * DIST_FROM_CUBE), 
            Vec3::ZERO, 
            Vec3::Y
        );

        self.ctx.write_buffer(self.camera_ubo, 0, &Self::serialize_cam(self.camera, self.projection));

        self.rpass_builder.clear();
        let surf_texture = self.ctx.get_surface_texture();
        
        self.rpass_builder.set_color_op(Some(&[0.0, 0.0, 0.0, 1.0]), palgl::StoreOp::Store);
        self.rpass_builder.push_color_attachment(&self.ctx, surf_texture);
        
        self.rpass_builder.set_depth_op(Some(&1.0), palgl::StoreOp::Discard);
        self.rpass_builder.set_depth_stencil_attachment(&self.ctx, self.depth);


        self.ctx.rpass_begin(&mut self.rpass_builder);

        self.ctx.rpass_set_pipeline(self.pipeline);
        
        // Bind our bind group at slot 0
        {
            self.bg_builder.clear();
            self.bg_builder.push_sampler(&mut self.ctx, 0, self.sampler);
            self.bg_builder.push_texture(&mut self.ctx, 1, self.texture);
            self.bg_builder.push_buffer(&mut self.ctx, 2, self.camera_ubo);

            self.ctx.rpass_set_bind_group(0, self.bg_layout, &mut self.bg_builder);
        }
        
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
                .with_title("Cube")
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