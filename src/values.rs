//! All enums must start with 1, since this allows us to treat 0s in the C API as "None".

macro_rules! decl_enum_clone {
    ($(#[$smeta:meta])* $name:ident of $og:ty {
        $(
            $(#[$vmeta:meta])*
            $var:ident = $disc:expr => $maps:expr
        ),* $(,)*
    }) => {

        $(#[$smeta])*
        #[derive(Debug, Clone, Copy)]
        #[repr(u32)]
        pub enum $name {
            $(
                $(#[$vmeta])*
                $var = $disc
            ),*
        }

        impl From<$name> for $og {
            fn from(value: $name) -> Self {
                match value {
                    $(
                        $name::$var => $maps
                    ),*
                }
            }
        }
    };
}

decl_enum_clone!(TextureSampleType of wgpu::TextureSampleType {
    FloatFilterable = 1 => Self::Float { filterable: true },
    FloatNonFilterable = 2 => Self::Float { filterable: false },
    Depth = 3 => Self::Depth,
    Sint = 4 => Self::Sint,
    Uint = 5 => Self::Uint,
});


decl_enum_clone!(BufferBindingType of wgpu::BufferBindingType {
    Uniform = 1 => Self::Uniform,
    // Storage = 2 => Self::Storage { read_only: false },
    // StorageReadOnly = 3 => Self::Storage { read_only: true },
});

decl_enum_clone!(IndexFormat of wgpu::IndexFormat {
    Uint16 = 1 => Self::Uint16,
    Uint32 = 2 => Self::Uint32
});

decl_enum_clone!(CompareFunction of wgpu::CompareFunction {
    Never = 1 => Self::Never,
    Less = 2 => Self::Less,
    Equal = 3 => Self::Equal,
    LessEqual = 4 => Self::LessEqual,
    Greater = 5 => Self::Greater,
    NotEqual = 6 => Self::NotEqual,
    GreaterEqual = 7 => Self::GreaterEqual,
    Always = 8 => Self::Always,
});

decl_enum_clone!(StencilOperation of wgpu::StencilOperation {
    /// Keep stencil value unchanged.
    Keep = 1 => Self::Keep,

    /// Set stencil value to zero.
    Zero = 2 => Self::Zero,

    /// Replace stencil value with value provided in most recent call to
    /// [`RenderPass::set_stencil_reference`][RPssr].
    Replace = 3 => Self::Replace,

    /// Bitwise inverts stencil value.
    Invert = 4 => Self::Invert,

    /// Increments stencil value by one, clamping on overflow.
    IncrementClamp = 5 => Self::IncrementClamp,

    /// Decrements stencil value by one, clamping on underflow.
    DecrementClamp = 6 => Self::DecrementClamp,

    /// Increments stencil value by one, wrapping on overflow.
    IncrementWrap = 7 => Self::IncrementWrap,

    /// Decrements stencil value by one, wrapping on underflow.
    DecrementWrap = 8 => Self::DecrementWrap,
});

decl_enum_clone!(DepthWriteEnabled of bool {
    True = 1 => true,
    False = 2 => false
});

decl_enum_clone!(PrimitiveTopology of wgpu::PrimitiveTopology {
    /// Vertex data is a list of points. Each vertex is a new point.
    PointList = 1 => Self::PointList,

    /// Vertex data is a list of lines. Each pair of vertices composes a new line.
    ///
    /// Vertices `0 1 2 3` create two lines `0 1` and `2 3`
    LineList = 2 => Self::LineList,
    
    /// Vertex data is a strip of lines. Each set of two adjacent vertices form a line.
    ///
    /// Vertices `0 1 2 3` create three lines `0 1`, `1 2`, and `2 3`.
    LineStrip = 3 => Self::LineStrip,

    /// Vertex data is a list of triangles. Each set of 3 vertices composes a new triangle.
    ///
    /// Vertices `0 1 2 3 4 5` create two triangles `0 1 2` and `3 4 5`
    TriangleList = 4 => Self::TriangleList,
    
    /// Vertex data is a triangle strip. Each set of three adjacent vertices form a triangle.
    ///
    /// Vertices `0 1 2 3 4 5` create four triangles `0 1 2`, `2 1 3`, `2 3 4`, and `4 3 5`
    TriangleStrip = 5 => Self::TriangleStrip,
});

decl_enum_clone!(FrontFace of wgpu::FrontFace {
    /// Triangles with vertices in counter clockwise order are considered the front face.
    ///
    /// This is the default with right handed coordinate spaces.
    Ccw = 1 => Self::Ccw,

    /// Triangles with vertices in clockwise order are considered the front face.
    ///
    /// This is the default with left handed coordinate spaces.
    Cw = 2 => Self::Cw,
});

decl_enum_clone!(PolygonMode of wgpu::PolygonMode {
    /// Polygons are filled
    Fill = 1 => Self::Fill,

    /// Polygons are drawn as line segments
    Line = 2 => Self::Line,

    /// Polygons are drawn as points
    Point = 3 => Self::Point,
});

decl_enum_clone!(VertexStepMode of wgpu::VertexStepMode {
    /// Vertex data is advanced every vertex.
    Vertex = 1 => Self::Vertex,

    /// Vertex data is advanced every instance.
    Instance = 2 => Self::Instance,
});

decl_enum_clone!(VertexFormat of wgpu::VertexFormat {
    /// One unsigned byte (u8). `u32` in shaders.
    Uint8 = 1 => Self::Uint8,

    /// Two unsigned bytes (u8). `vec2<u32>` in shaders.
    Uint8x2 = 2 => Self::Uint8x2,

    /// Four unsigned bytes (u8). `vec4<u32>` in shaders.
    Uint8x4 = 3 => Self::Uint8x4,

    /// One signed byte (i8). `i32` in shaders.
    Sint8 = 4 => Self::Sint8,

    /// Two signed bytes (i8). `vec2<i32>` in shaders.
    Sint8x2 = 5 => Self::Sint8x2,

    /// Four signed bytes (i8). `vec4<i32>` in shaders.
    Sint8x4 = 6 => Self::Sint8x4,

    /// One unsigned byte (u8). [0, 255] converted to float [0, 1] `f32` in shaders.
    Unorm8 = 7 => Self::Unorm8,

    /// Two unsigned bytes (u8). [0, 255] converted to float [0, 1] `vec2<f32>` in shaders.
    Unorm8x2 = 8 => Self::Unorm8x2,
    
    /// Four unsigned bytes (u8). [0, 255] converted to float [0, 1] `vec4<f32>` in shaders.
    Unorm8x4 = 9 => Self::Unorm8x4,

    /// One signed byte (i8). [&minus;127, 127] converted to float [&minus;1, 1] `f32` in shaders.
    Snorm8 = 10 => Self::Snorm8,

    /// Two signed bytes (i8). [&minus;127, 127] converted to float [&minus;1, 1] `vec2<f32>` in shaders.
    Snorm8x2 = 11 => Self::Snorm8x2,

    /// Four signed bytes (i8). [&minus;127, 127] converted to float [&minus;1, 1] `vec4<f32>` in shaders.
    Snorm8x4 = 12 => Self::Snorm8x4,

    /// One unsigned short (u16). `u32` in shaders.
    Uint16 = 13 => Self::Uint16,

    /// Two unsigned shorts (u16). `vec2<u32>` in shaders.
    Uint16x2 = 14 => Self::Uint16x2,

    /// Four unsigned shorts (u16). `vec4<u32>` in shaders.
    Uint16x4 = 15 => Self::Uint16x4,

    /// One signed short (i16). `i32` in shaders.
    Sint16 = 16 => Self::Sint16,

    /// Two signed shorts (i16). `vec2<i32>` in shaders.
    Sint16x2 = 17 => Self::Sint16x2,

    /// Four signed shorts (i16). `vec4<i32>` in shaders.
    Sint16x4 = 18 => Self::Sint16x4,

    /// One unsigned short (u16). [0, 65535] converted to float [0, 1] `f32` in shaders.
    Unorm16 = 19 => Self::Unorm16,

    /// Two unsigned shorts (u16). [0, 65535] converted to float [0, 1] `vec2<f32>` in shaders.
    Unorm16x2 = 20 => Self::Unorm16x2,

    /// Four unsigned shorts (u16). [0, 65535] converted to float [0, 1] `vec4<f32>` in shaders.
    Unorm16x4 = 21 => Self::Unorm16x4,

    /// One signed short (i16). [&minus;32767, 32767] converted to float [&minus;1, 1] `f32` in shaders.
    Snorm16 = 22 => Self::Snorm16,

    /// Two signed shorts (i16). [&minus;32767, 32767] converted to float [&minus;1, 1] `vec2<f32>` in shaders.
    Snorm16x2 = 23 => Self::Snorm16x2,

    /// Four signed shorts (i16). [&minus;32767, 32767] converted to float [&minus;1, 1] `vec4<f32>` in shaders.
    Snorm16x4 = 24 => Self::Snorm16x4,

    /// One half-precision float (no Rust equiv). `f32` in shaders.
    Float16 = 25 => Self::Float16,

    /// Two half-precision floats (no Rust equiv). `vec2<f32>` in shaders.
    Float16x2 = 26 => Self::Float16x2,

    /// Four half-precision floats (no Rust equiv). `vec4<f32>` in shaders.
    Float16x4 = 27 => Self::Float16x4,

    /// One single-precision float (f32). `f32` in shaders.
    Float32 = 28 => Self::Float32,

    /// Two single-precision floats (f32). `vec2<f32>` in shaders.
    Float32x2 = 29 => Self::Float32x2,

    /// Three single-precision floats (f32). `vec3<f32>` in shaders.
    Float32x3 = 30 => Self::Float32x3,

    /// Four single-precision floats (f32). `vec4<f32>` in shaders.
    Float32x4 = 31 => Self::Float32x4,

    /// One unsigned int (u32). `u32` in shaders.
    Uint32 = 32 => Self::Uint32,

    /// Two unsigned ints (u32). `vec2<u32>` in shaders.
    Uint32x2 = 33 => Self::Uint32x2,

    /// Three unsigned ints (u32). `vec3<u32>` in shaders.
    Uint32x3 = 34 => Self::Uint32x3,

    /// Four unsigned ints (u32). `vec4<u32>` in shaders.
    Uint32x4 = 35 => Self::Uint32x4,

    /// One signed int (i32). `i32` in shaders.
    Sint32 = 36 => Self::Sint32,

    /// Two signed ints (i32). `vec2<i32>` in shaders.
    Sint32x2 = 37 => Self::Sint32x2,

    /// Three signed ints (i32). `vec3<i32>` in shaders.
    Sint32x3 = 38 => Self::Sint32x3,

    /// Four signed ints (i32). `vec4<i32>` in shaders.
    Sint32x4 = 39 => Self::Sint32x4
});

decl_enum_clone!(BlendState of wgpu::BlendState {
    Additive = 1 => Self::ADDITIVE,
    AlphaBlending = 2 => Self::ALPHA_BLENDING,
    PremultipliedAlphaBlending = 3 => Self::PREMULTIPLIED_ALPHA_BLENDING,
    Replace = 4 => Self::REPLACE
});

decl_enum_clone!(StoreOp of wgpu::StoreOp {
    /// Stores the resulting value of the render pass for this attachment.
    Store = 1 => Self::Store,
    
    /// Discards the resulting value of the render pass for this attachment.
    ///
    /// The attachment will be treated as uninitialized afterwards.
    /// (If only either Depth or Stencil texture-aspects is set to `Discard`,
    /// the respective other texture-aspect will be preserved.)
    ///
    /// This can be significantly faster on tile-based render hardware.
    ///
    /// Prefer this if the attachment is not read by subsequent passes.
    Discard = 2 => Self::Discard,
});

decl_enum_clone!(PowerPreference of wgpu::PowerPreference {
    LowPower = 1 => Self::LowPower,
    HighPerformance = 2 => Self::HighPerformance,
});

decl_enum_clone!(TextureAspect of wgpu::TextureAspect {
    All = 1 => Self::All,
    
    /// Stencil.
    StencilOnly = 2 => Self::StencilOnly,
    
    /// Depth.
    DepthOnly = 3 => Self::DepthOnly,

    /// Plane 0.
    Plane0 = 4 => Self::Plane0,
    
    /// Plane 1.
    Plane1 = 5 => Self::Plane1,
    
    /// Plane 2.
    Plane2 = 6 => Self::Plane2,
});

decl_enum_clone!(TextureFormat of wgpu::TextureFormat {
    // --- Color


    /// Red channel only. 8 bit integer per channel. 0, 255 converted to/from float 0, 1 in shader.
    R8Unorm = 1 => Self::R8Unorm,

    /// Red and green channels. 8 bit integer per channel. 0, 255 converted to/from float 0, 1 in shader.
    Rg8Unorm = 2 => Self::Rg8Unorm,

    /// Red, green, blue, and alpha channels. 8 bit integer per channel. 0, 255 converted to/from float 0, 1 in shader.
    Rgba8Unorm = 3 => Self::Rgba8Unorm,

    /// Red, green, blue, and alpha channels. 8 bit integer per channel. Srgb-color 0, 255 converted to/from linear-color float 0, 1 in shader.
    Rgba8UnormSrgb = 4 => Self::Rgba8UnormSrgb,

    /// Red, green, blue, and alpha channels. 10 bit integer for RGB channels, 2 bit integer for alpha channel. 0, 1023 (0, 3 for alpha) converted to/from float 0, 1 in shader.
    Rgb10a2Unorm = 5 => Self::Rgb10a2Unorm,


    // --- Floating point


    /// Red channel only. 16 bit float per channel. Float in shader.
    R16Float = 6 => Self::R16Float,

    /// Red and green channels. 16 bit float per channel. Float in shader.
    Rg16Float = 7 => Self::Rg16Float,

    /// Red, green, blue, and alpha channels. 16 bit float per channel. Float in shader.
    Rgba16Float = 8 => Self::Rgba16Float,

    /// Red channel only. 32 bit float per channel. Float in shader.
    R32Float = 9 => Self::R32Float,


    // --- Depth / stencil


    /// Special depth format with 16 bit integer depth.
    Depth16Unorm = 10 => Self::Depth16Unorm,

    /// Special depth format with at least 24 bit integer depth.
    Depth24Plus = 11 => Self::Depth24Plus,

    /// Special depth/stencil format with at least 24 bit integer depth and 8 bits integer stencil.
    Depth24PlusStencil8 = 12 => Self::Depth24PlusStencil8,
    
    /// Special depth format with 32 bit floating point depth.
    Depth32Float = 13 => Self::Depth32Float,

    // --- Compressed

    /// 4x4 block compressed texture. 8 bytes per block (4 bit/px). Complex pallet. 8 bit integer RGB. 0, 255 converted to/from float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    Etc2Rgb8Unorm = 14 => Self::Etc2Rgb8Unorm,

    /// 4x4 block compressed texture. 8 bytes per block (4 bit/px). Complex pallet. 8 bit integer RGB. Srgb-color 0, 255 converted to/from linear-color float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    Etc2Rgb8UnormSrgb = 15 => Self::Etc2Rgb8UnormSrgb,

    /// 4x4 block compressed texture. 8 bytes per block (4 bit/px). Complex pallet. 8 bit integer RGB + 1 bit alpha. 0, 255 (0, 1 for alpha) converted to/from float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    Etc2Rgb8A1Unorm = 16 => Self::Etc2Rgb8A1Unorm,

    /// 4x4 block compressed texture. 16 bytes per block (8 bit/px). Complex pallet. 8 bit integer RGB + 8 bit alpha. 0, 255 converted to/from float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    Etc2Rgba8Unorm = 17 => Self::Etc2Rgba8Unorm,

    /// 4x4 block compressed texture. 16 bytes per block (8 bit/px). Complex pallet. 8 bit integer RGB + 8 bit alpha. Srgb-color 0, 255 converted to/from linear-color float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    Etc2Rgba8UnormSrgb = 18 => Self::Etc2Rgba8UnormSrgb,

    /// 4x4 block compressed texture. 8 bytes per block (4 bit/px). Complex pallet. 11 bit integer R. 0, 255 converted to/from float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    EacR11Unorm = 19 => Self::EacR11Unorm,

    /// 4x4 block compressed texture. 16 bytes per block (8 bit/px). Complex pallet. 11 bit integer R + 11 bit integer G. 0, 255 converted to/from float 0, 1 in shader.
    /// `Features::TEXTURE_COMPRESSION_ETC2` must be enabled to use this texture format.
    EacRg11Unorm = 20 => Self::EacRg11Unorm,

    // Surfaces
    Bgra8Unorm = 21 => Self::Bgra8Unorm,

    Bgra8UnormSrgb = 22 => Self::Bgra8UnormSrgb
});

decl_enum_clone!(TextureViewDimension of wgpu::TextureViewDimension {
    /// A two dimensional texture. `texture_2d` in WGSL and `texture2D` in GLSL.
    D2 = 1 => Self::D2,

    /// A two dimensional array texture. `texture_2d_array` in WGSL and `texture2DArray` in GLSL.
    D2Array = 2 => Self::D2Array,

    /// A cubemap texture. `texture_cube` in WGSL and `textureCube` in GLSL.
    Cube = 3 => Self::Cube,

    /// A three dimensional texture. `texture_3d` in WGSL and `texture3D` in GLSL.
    D3 = 4 => Self::D3,
});

decl_enum_clone!(SamplerBindingType of wgpu::SamplerBindingType {
    /// The sampling result is produced based on more than a single color sample from a texture,
    /// e.g. when bilinear interpolation is enabled.
    Filtering = 1 => Self::Filtering,

    /// The sampling result is produced based on a single color sample from a texture.
    NonFiltering = 2 => Self::NonFiltering,
    
    /// Use as a comparison sampler instead of a normal sampler.
    /// For more info take a look at the analogous functionality in OpenGL: <https://www.khronos.org/opengl/wiki/Sampler_Object#Comparison_mode>.
    Comparison = 3 => Self::Comparison,
});

decl_enum_clone!(AddressMode of wgpu::AddressMode {
    /// Clamp the value to the edge of the texture
    ///
    /// -0.25 -> 0.0
    /// 1.25  -> 1.0
    ClampToEdge = 1 => Self::ClampToEdge,
    /// Repeat the texture in a tiling fashion
    ///
    /// -0.25 -> 0.75
    /// 1.25 -> 0.25
    Repeat = 2 => Self::Repeat,
    /// Repeat the texture, mirroring it every repeat
    ///
    /// -0.25 -> 0.25
    /// 1.25 -> 0.75
    MirrorRepeat = 3 => Self::MirrorRepeat,
    /// Clamp the value to the border of the texture
    /// Requires feature [`Features::ADDRESS_MODE_CLAMP_TO_BORDER`]
    ///
    /// -0.25 -> border
    /// 1.25 -> border
    ClampToBorder = 4 => Self::ClampToBorder,
});

decl_enum_clone!(FilterMode of wgpu::FilterMode {
    /// Nearest neighbor sampling.
    ///
    /// This creates a pixelated effect.
    Nearest = 1 => Self::Nearest,
    /// Linear Interpolation
    ///
    /// This makes textures smooth but blurry.
    Linear = 2 => Self::Linear,
});

decl_enum_clone!(MipmapFilterMode of wgpu::MipmapFilterMode {
    /// Nearest neighbor sampling.
    ///
    /// This creates a pixelated effect.
    Nearest = 1 => Self::Nearest,
    /// Linear Interpolation
    ///
    /// This makes textures smooth but blurry.
    Linear = 2 => Self::Linear,
});