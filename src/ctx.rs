//! Everything related to the global context - initialisation and everything

use std::num::NonZeroU64;

use wgpu::util::DeviceExt;

use crate::{AddressMode, BindGroupBuilder, BindGroupLayoutId, BufferUsages, FilterMode, MipmapFilterMode, PipelineLayoutId, PowerPreference, SamplerId, Texture, TextureAspect, TextureFormat, TextureUsages, builders::{BindGroupLayoutBuilder, RenderPassBuilder, RenderPipelineConfig, VertexBufferLayout}, object::{BufferId, ObjectStorage, RPipelineId, ShaderId, TextureId}, rwh::{DisplayHandle, WindowHandle}, values::IndexFormat};

pub struct SurfaceHandles {
    pub raw_display_handle: Option<DisplayHandle>,
    pub raw_window_handle: WindowHandle
}

#[derive(Debug)]
pub struct PalCtxConfig {
    pub init_width: u32,
    pub init_height: u32,

    pub backends: wgpu::Backends,
    pub power_preference: Option<PowerPreference>,
    pub force_fallback_adapter: bool,
    pub required_features: wgpu::Features,
    pub required_limits: wgpu::Limits
}

impl Default for PalCtxConfig {
    fn default() -> Self {
        Self {
            init_height: 512,
            init_width: 512,

            backends: wgpu::Backends::default(),
            power_preference: None,
            force_fallback_adapter: false,
            required_features: wgpu::Features::default(),
            required_limits: wgpu::Limits::default()
        }
    }
}

/// A graphics context with all the neccessary graphics state
pub struct PalCtx {
    device: wgpu::Device,
    queue: wgpu::Queue,
    instance: wgpu::Instance,
    
    objects: ObjectStorage,
    
    surface: Option<wgpu::Surface<'static>>,
    /// A permanent surface ID that's mapped to a texture ID. This allows the user to retrieve the current surface as a texture object. 
    surface_id: TextureId,
    surface_texture: Option<(wgpu::SurfaceTexture, wgpu::TextureView)>,
    surface_conf: wgpu::SurfaceConfiguration,
    new_surface_conf: Option<wgpu::SurfaceConfiguration>,

    /// The current command encoder
    command_encoder: Option<wgpu::CommandEncoder>,

    /// The current render pass. While present - nothing can be done with the command encoder
    render_pass: Option<wgpu::RenderPass<'static>>
}

impl PalCtx {
    /// # Safety
    /// Unsafe display/window handles could be passed when initializing the context.
    async unsafe fn new(handles: SurfaceHandles, conf: &PalCtxConfig) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { 
            display: None,
            backends: conf.backends,
            flags: wgpu::InstanceFlags::default(), 
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default()
        });

        let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { 
            raw_display_handle: handles.raw_display_handle.map(|h| *h.handle()), 
            raw_window_handle: *handles.raw_window_handle.handle()
        })}.unwrap();

        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: conf.power_preference.map(|pp| pp.into()).unwrap_or_default(),
            force_fallback_adapter: conf.force_fallback_adapter,
            compatible_surface: None,
            apply_limit_buckets: false
        }).await.unwrap();

    
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_features: conf.required_features,
            required_limits: conf.required_limits.clone(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off
        }).await.unwrap();

        let command_encoder = None;
        let render_pass = None;
        
        let mut objects = ObjectStorage::new();
        
        let surface_conf = {
            let caps = surface.get_capabilities(&adapter);

            let surface_format = caps.formats.iter()
                .find(|f| f.is_srgb())
                .copied()
                .unwrap_or(caps.formats[0]);

            wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: surface_format,
                alpha_mode: caps.alpha_modes[0],
                width: conf.init_width,
                height: conf.init_height,
                present_mode: wgpu::PresentMode::Fifo,
                view_formats: vec![],
                color_space: wgpu::SurfaceColorSpace::Auto,
                desired_maximum_frame_latency: 2
            }
        };

        let surface = Some(surface);
        let surface_id = objects.new_surface_texture();
        let surface_texture = None;

        let new_surface_conf = None;

        let mut this = Self {
            instance,
            surface,
            device,
            queue,

            objects,
            surface_id,
            surface_conf,
            surface_texture,
            new_surface_conf,

            command_encoder,
            render_pass,
        };

        this.update_and_grab_surface();

        this
    }

    /// Set a device lost callback
    pub fn set_device_lost_callback<F>(&mut self, f: F)
    where F: Fn(wgpu::DeviceLostReason) + Send + 'static  {
        self.device.set_device_lost_callback(move |reason, _| (f)(reason));
    }

    /// Check whether a render pass is currently active. While one is active, writing commands to a command encoder is impossible. 
    pub fn render_pass_active(&mut self) -> bool {
        self.render_pass.is_some()
    }

    fn grab_next_surface(&mut self) {
        self.surface_texture = None;


        let surface = match self.surface.as_ref() {
            Some(surf) => surf,
            None => return
        };

        let mut retry = true;
        let mut retry_available = true;

        while retry {
            retry = false;

            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Lost => { return }
                wgpu::CurrentSurfaceTexture::Occluded => {},
                wgpu::CurrentSurfaceTexture::Timeout => {},
                wgpu::CurrentSurfaceTexture::Validation => {},
                wgpu::CurrentSurfaceTexture::Outdated => {
                    surface.configure(&self.device, &self.surface_conf);

                    if retry_available {
                        (retry, retry_available) = (true, false);
                    }
                },
                wgpu::CurrentSurfaceTexture::Suboptimal(surf) => {
                    // A simple trick to make sure that we do reconfigure our surface at the end of the frame
                    self.new_surface_conf = Some(self.surface_conf.clone());

                    let view = surf.texture.create_view(&wgpu::TextureViewDescriptor::default());

                    self.surface_texture = Some((surf, view));
                },
                wgpu::CurrentSurfaceTexture::Success(surf) => {
                    let view = surf.texture.create_view(&wgpu::TextureViewDescriptor::default());
                    self.surface_texture = Some((surf, view))
                },
            }
        }
    }

    /// Reconfigure our surface and grab the next available texture.
    /// 
    /// Should be called at the end of each frame.
    fn update_and_grab_surface(&mut self) {
        self.surface_texture = None;

        // Apply our new surface configuration
        if let Some(surface_conf) = self.new_surface_conf.take() {
            self.surface_conf = surface_conf;
        }

        if let Some(surf) = self.surface.as_ref() {
            surf.configure(&self.device, &self.surface_conf);
        }

        self.grab_next_surface();
    }

    /// Recreate the surface with new handles. Relevant for platforms like android.
    pub unsafe fn create_surface(&mut self, handles: SurfaceHandles) {
        self.destroy_surface();
        
        self.surface_texture = None;
        self.surface = None;

        self.surface = Some(unsafe { self.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { 
            raw_display_handle: handles.raw_display_handle.map(|h| *h.handle()), 
            raw_window_handle: *handles.raw_window_handle.handle()
        })}.unwrap());

        // Queue surface configuration for our new surface 
        self.new_surface_conf = Some(self.surface_conf.clone());
    }

    /// Destroy the current surface. Relevant for platforms like android.
    pub fn destroy_surface(&mut self) {
        self.drop_render_pass();
        self.drop_command_encoder();
        
        self.surface_texture = None;
        self.surface = None;
    }

    /// Resize the surface
    pub fn resize_surface(&mut self, width: u32, height: u32) {
        let mut surface_conf = self.surface_conf.clone();
        surface_conf.width = width;
        surface_conf.height = height;

        self.new_surface_conf = Some(surface_conf);

        self.update_and_grab_surface();
    }

    /// Put a render pass
    fn set_render_pass(&mut self, rpass: wgpu::RenderPass<'static>) {
        self.render_pass.replace(rpass);
    }

    fn drop_render_pass(&mut self) {
        let _ = self.render_pass.take();
    }

    fn drop_command_encoder(&mut self) {
        let _ = self.command_encoder.take();
    }

    /// Get a command encoder to write commands to (will lazily create one if one doesn't exist)
    fn with_command_encoder<F>(&mut self, f: F)
    where F: FnOnce(&mut wgpu::CommandEncoder) {
        
        // Don't do anything, we currently have a render pass active
        if self.render_pass_active() {
            return;
        }

        let encoder = self.command_encoder.get_or_insert(
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
        );

        f(encoder);
    }

    /// Submit any work that was written to our command encoder
    /// 
    /// Usually you only need to call this if you have some dependencies and need results now (for example writing and then reading from a buffer).
    /// By default there's no need to call this, since `commit_frame` does everything automatically.
    pub fn submit_commands(&mut self) {
        self.drop_render_pass();
        
        if let Some(encoder) = self.command_encoder.take() {
            self.queue.submit([encoder.finish()]);
        } 
    }

    /// Create a new buffer from the provided size, usage and optional mapping parameter
    pub fn new_buffer(&mut self, size: u64, usage: BufferUsages, mapped_at_creation: bool) -> BufferId {
        self.objects.new_buffer(self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::from_bits_truncate(usage),
            mapped_at_creation
        }).into())
    }

    /// Create a new buffer with the provided contents
    pub fn new_buffer_data(&mut self, contents: &[u8], usage: BufferUsages) -> BufferId {
        self.objects.new_buffer(self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage: wgpu::BufferUsages::from_bits_truncate(usage)
        }).into())
    }

    /// Create a new buffer slice from an existing buffer. This can fail if the slice is invalid or the buffer handle. 
    pub fn new_buffer_slice(&mut self, buffer: BufferId, index: u64, size: Option<NonZeroU64>) -> Option<BufferId> {
        match self.objects.get_buffer(buffer).cloned() {
            Some(buffer) => {
                Some(
                    self.objects.new_buffer(buffer.slice(index, size)?)
                )
            },
            None => None
        }

    }

    /// Create a new shader module
    pub fn new_shader(&mut self, wgsl: &str) -> ShaderId {
        self.objects.new_shader(
            self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(wgsl))
            })
        )
    }

    /// A helper utility for getting a texture view from the provided texture ID
    /// 
    /// Specifically exist to also find surface textures
    pub(crate) fn get_texture_view(&self, texture: TextureId) -> Option<wgpu::TextureView> {
        if texture == self.surface_id {
            self.surface_texture.as_ref().map(|(_, view)| view.clone())
        } else {
            self.objects.get_texture_view(texture)
        }
    }

    pub(crate) fn objects(&self) -> &ObjectStorage {
        &self.objects
    }

    /// Create a new texture with the provided parameters
    /// 
    /// - `size` = the dimensions of a texture (depending on a dimension it could mean different things)
    /// - `dimension` = how to interpret the size (A single 2D texture, an array of 2D textures, a cube or a 3D texture)
    /// - `mip_level_count` = how many mip layers this texture has (leave at 1 if there's none)
    /// - `sample_count` = whether the texture is multisampled (leave at 1 if not)
    fn new_texture(
        &mut self, 
        size: wgpu::Extent3d, 
        dimension: wgpu::TextureDimension,
        mip_level_count: Option<u32>,
        sample_count: Option<u32>, 
        format: TextureFormat,
        usage: TextureUsages
    ) -> TextureId {
        let format = format.into();
        let usage = wgpu::TextureUsages::from_bits_truncate(usage);
        
        self.objects.new_texture(Texture::new(self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: mip_level_count.unwrap_or(1),
            sample_count: sample_count.unwrap_or(1),
            dimension,
            format,
            usage,
            view_formats: &[format]
        })))
    }

    /// A simplified version of [PalCtx::new_texture] for 2D textures
    pub fn new_texture2d(
        &mut self, 
        size: (u32, u32), 
        mip_level_count: Option<u32>,
        sample_count: Option<u32>, 
        format: TextureFormat,
        usage_flags: TextureUsages
    ) -> TextureId {
        self.new_texture(
            wgpu::Extent3d{ width: size.0, height: size.1, depth_or_array_layers: 1}, 
            wgpu::TextureDimension::D2, 
            mip_level_count, 
            sample_count, 
            format, 
            usage_flags
        )
    }

    /// A simplified version of [PalCtx::new_texture] for 3D textures
    pub fn new_texture3d(
        &mut self, 
        size: (u32, u32, u32),
        mip_level_count: Option<u32>, 
        format: TextureFormat,
        usage_flags: TextureUsages
    ) -> TextureId {
        self.new_texture(
            wgpu::Extent3d{ width: size.0, height: size.1, depth_or_array_layers: size.2}, 
            wgpu::TextureDimension::D3, 
            mip_level_count, 
            None, 
            format, 
            usage_flags 
        )
    }

    /// A simplified version of [PalCtx::new_texture] for 3D textures
    pub fn new_texture2d_array(
        &mut self, 
        size: (u32, u32),
        layers: u32, 
        mip_level_count: Option<u32>, 
        format: TextureFormat,
        usage: u32
    ) -> TextureId {
        self.new_texture(
            wgpu::Extent3d{ width: size.0, height: size.1, depth_or_array_layers: layers}, 
            wgpu::TextureDimension::D2, 
            mip_level_count, 
            None, 
            format, 
            usage
        )
    }

    /// Get the current surface texture 
    pub fn get_surface_texture(&mut self) -> TextureId {
        self.surface_id
    }

    /// Get the current surface texture format
    pub fn get_surface_texture_format(&mut self) -> TextureFormat {
        match self.surface_conf.format {
            wgpu::TextureFormat::Bgra8UnormSrgb => TextureFormat::Bgra8UnormSrgb,
            _ => TextureFormat::Bgra8Unorm,
        }
    }

    pub fn new_sampler_simple(&mut self, address_mode: AddressMode, filter: FilterMode, mipmap_filter: MipmapFilterMode) -> SamplerId {
        let address_mode = address_mode.into();
        let filter = filter.into();
        let mipmap_filter = mipmap_filter.into();

        self.objects.new_sampler(self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: address_mode,
            address_mode_v: address_mode,
            address_mode_w: address_mode,

            mag_filter: filter,
            min_filter: filter,
            mipmap_filter,
            ..Default::default()
        }))
    }

    /// Create a new bind group layout
    pub fn new_bind_group_layout(&mut self, layout: &BindGroupLayoutBuilder) -> BindGroupLayoutId {
        let bgl = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: layout.build()
        });

        self.objects.new_bind_group_layout(bgl)
    }

    /// Create a new pipeline layout from the list of bind group layout IDs (which can be null)
    pub fn new_pipeline_layout(&mut self, layouts: &[BindGroupLayoutId]) -> PipelineLayoutId {

        let layouts: Vec<Option<&wgpu::BindGroupLayout>> = layouts.iter().map(|lid|
            self.objects.get_bind_group_layout(*lid)
        ).collect();

        self.objects.new_pipeline_layout(self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &layouts,
            immediate_size: 0
        }))
    }

    /// Create a ne render pipeline from the provided shader, layout, vertex buffer layouts and primitive state.
    /// 
    /// Fails if the texture ID is invalid
    pub fn new_render_pipeline(
        &mut self, 
        shader: ShaderId, 
        pipeline_layout: PipelineLayoutId,
        vertex_buffer_layout: &VertexBufferLayout,
        pipeline_config: &RenderPipelineConfig
    ) -> Option<RPipelineId> {
        let shader = match self.objects.get_shader(shader) {
            Some(shader) => shader,
            None => return None
        };

        let pipeline_layout = match self.objects.get_pipeline_layout(pipeline_layout) {
            Some(pipeline_layout) => pipeline_layout,
            None => return None
        };
        
        let fragment = if !pipeline_config.color_targets.is_empty() {
            Some(wgpu::FragmentState {
                module: shader,
                entry_point: None,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &pipeline_config.color_targets
            })
        } else {
            None
        };

        let rpipeline = self.objects.new_rpipeline(self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: None,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &vertex_buffer_layout.build()
            },
            fragment,
            primitive: pipeline_config.primitive,
            depth_stencil: pipeline_config.depth_stencil.clone(),
            multisample: pipeline_config.multisample,

            cache: None,
            multiview_mask: None
        }));

        Some(rpipeline)
    }

    pub fn free_buffer(&mut self, buffer: BufferId) {
        self.objects.free_buffer(buffer);
    }

    pub fn free_texture(&mut self, texture: TextureId) {
        self.objects.free_texture(texture);
    }

    pub fn free_sampler(&mut self, sampler: SamplerId) {
        self.objects.free_sampler(sampler);
    }

    pub fn free_shader(&mut self, shader: ShaderId) {
        self.objects.free_shader(shader);
    }

    pub fn free_rpipeline(&mut self, pipeline: RPipelineId) {
        self.objects.free_rpipeline(pipeline);
    }

    pub fn free_pipeline_layout(&mut self, pipeline_layout: PipelineLayoutId) {
        self.objects.free_pipeline_layout(pipeline_layout);
    }

    pub fn free_bind_group_layout(&mut self, bind_group_layout: BindGroupLayoutId) {
        self.objects.free_bind_group_layout(bind_group_layout);
    }

    /// Write to a provided buffer with the provided offset
    pub fn write_buffer(&mut self, buffer: BufferId, offset: u64, data: &[u8]) {
        let buffer = match self.objects.get_buffer(buffer) { 
            Some(b) => b,
            None => return
        };

        self.queue.write_buffer(&buffer.buffer, buffer.offset+offset, data);
    }

    /// Write tot he provided texture.
    /// 
    /// - `data` specifies the binary image data
    /// - `mip_level` to which mip level to write (defaults to the first one)
    /// - `aspect` which aspect of a texture (usually keep it at [None], only ever useful for depth/stencil textures to specify to which part to write)
    /// - `origin` where to start writing the texture
    /// - `size` how much to write
    pub fn write_texture(
        &mut self, 
        texture: TextureId, 
        data: &[u8], 
        mip_level: Option<u32>,
        aspect: Option<TextureAspect>,
        origin: (u32, u32, u32),
        size: (u32, u32, u32),
    ) {
        let texture = match self.objects.get_texture(texture) { 
            Some(t) => t,
            None => return
        };

        let aspect = aspect.map(|a| a.into()).unwrap_or(wgpu::TextureAspect::All);
        let mip_level = mip_level.unwrap_or(0);

        // To some textures we cannot write, or, the aspect is simply wrong
        let block_bytes = if let Some(s) = texture.texture.format().block_copy_size(Some(aspect)) { s } else { return };

        let (block_width, block_height) = texture.texture.format().block_dimensions();

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture.texture,
                mip_level,
                origin: wgpu::Origin3d { x: origin.0, y: origin.1, z: origin.2 },
                aspect
            }, 
            data, 
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(texture.texture.width().div_ceil(block_width) * block_bytes),
                rows_per_image: Some(texture.texture.height().div_ceil(block_height))
            }, 
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: size.2 }
        );
    }

    /// Similar to [PalCtx::write_texture], but writes to the entire texture. 
    pub fn write_texture_full(
        &mut self, 
        texture: TextureId, 
        data: &[u8], 
        mip_level: Option<u32>,
        aspect: Option<TextureAspect>,
    ) {
        let size = match self.objects.get_texture(texture) {
            Some(texture) => texture.texture.size(),
            None => return
        };

        self.write_texture(texture, data, mip_level, aspect, (0, 0, 0), (size.width, size.height, size.depth_or_array_layers));
    }

    /// Begin a new render pass
    /// 
    /// It's important that render pass 
    pub fn rpass_begin(&mut self, rpass_builder: &mut RenderPassBuilder) {
        // Make sure that we first drop our existing render pass if one existed
        self.drop_render_pass();

        let mut rpass = None;
        self.with_command_encoder(|enc| {
            rpass = Some(rpass_builder.build_rpass(enc).forget_lifetime());
        });

        // And now replace it
        if let Some(rpass) = rpass {
            self.set_render_pass(rpass);
        }
    }

    /// Set bind group to the current slot from the provided layout
    pub fn rpass_set_bind_group(&mut self, index: u32, layout: BindGroupLayoutId, bind_group_builder: &mut BindGroupBuilder) {
        let layout = self.objects.get_bind_group_layout(layout).cloned();

        if let (Some(rpass), Some(layout)) = (self.render_pass.as_mut(), layout) {
            
            // Either get an existing bind group, or create it manually
            let bg = match self.objects.get_bind_group(bind_group_builder.object_entries()) {
                Some(bg) => bg,
                None => {
                    let bg = bind_group_builder.make_bind_group(&self.device, &layout);
                    self.objects.make_bind_group(bind_group_builder.object_entries(), bg.clone())
                }
            };
            
            rpass.set_bind_group(index, Some(&bg), bind_group_builder.dynamic_offsets());
        }
    }

    /// Similar to `rpass_set_bind_group`, but push an empty slot 
    pub fn rpass_set_bind_group_void(&mut self, index: u32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.set_bind_group(index, None, &[]);
        }
    }


    pub fn rpass_set_pipeline(&mut self, pipeline: RPipelineId) {
        let pipeline = self.objects.get_rpipeline(pipeline);

        if let (Some(rpass), Some(pipeline)) = (self.render_pass.as_mut(), pipeline) {
            rpass.set_pipeline(pipeline);
        }      
    }

    pub fn rpass_set_index_buffer(&mut self, buffer: BufferId, index_format: IndexFormat) {
        let buffer = self.objects.get_buffer(buffer);

        if let (Some(rpass), Some(buffer)) = (self.render_pass.as_mut(), buffer) {
            rpass.set_index_buffer(buffer.to_slice(), index_format.into());
        }      
    }

    pub fn rpass_set_vertex_buffer(&mut self, slot: u32, buffer: BufferId) {
        let buffer = self.objects.get_buffer(buffer);

        if let (Some(rpass), Some(buffer)) = (self.render_pass.as_mut(), buffer) {
            rpass.set_vertex_buffer(slot, buffer.to_slice());
        }
    }

    pub fn rpass_set_scissor_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.set_scissor_rect(x, y, w, h);
        } 
    }

    pub fn rpass_set_viewport(&mut self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.set_viewport(x, y, w, h, min_depth, max_depth);
        } 
    }

    pub fn rpass_set_stencil_reference(&mut self, reference: u32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.set_stencil_reference(reference);
        } 
    }

    /// Draw without an index buffer
    pub fn rpass_draw(&mut self, vertex_ind: u32, vertices: u32, instance_ind: u32, instances: u32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.draw(vertex_ind..(vertex_ind+vertices), instance_ind..(instance_ind+instances));
        } 
    } 

    /// Draw using an index buffer
    pub fn rpass_draw_indexed(&mut self, indice_ind: u32, indices: u32, base_vertex: i32, instance_ind: u32, instances: u32) {
        if let Some(rpass) = self.render_pass.as_mut() {
            rpass.draw_indexed(indice_ind..(indice_ind+indices), base_vertex, instance_ind..(instance_ind+instances));
        } 
    }

    /// End and submit the current render pass (if one existed)
    pub fn rpass_end(&mut self) {
        self.drop_render_pass();
    }

    /// Render the current frame and perform polling
    pub fn commit_frame(&mut self) {
        self.submit_commands();
        
        if let Some((surf, _)) = self.surface_texture.take() {
            self.queue.present(surf);
        }
        
        let _ = self.device.poll(wgpu::PollType::Poll);

        // Perform any configuration and grab our next surface
        self.update_and_grab_surface();
    }
}

impl Drop for PalCtx {
    fn drop(&mut self) {
        // Make sure that our surface texture drops first
        self.surface_texture = None;
        self.command_encoder = None;
        self.render_pass = None;
    }
}

/// Initialize a new PalGL context
/// 
/// # Safety
/// This constructor is insafe because of arbitrary window/display handles handed to that context. 
pub unsafe fn new_palgl_ctx(handles: SurfaceHandles, conf: &PalCtxConfig) -> PalCtx {
    unsafe { pollster::block_on(PalCtx::new(handles, conf)) }
}