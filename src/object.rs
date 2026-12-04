use std::{collections::{HashMap, VecDeque}, hash::{DefaultHasher, Hash, Hasher}, num::NonZeroU64};

pub type ObjectId = u32;
type BindGroupKey = u64;

/// A simple ID generator and pool for managing object handles.
struct ObjectIDPool {
    counter: ObjectId,
    free: VecDeque<ObjectId>
}

impl ObjectIDPool {
    pub fn new() -> Self {
        // We start with 1, since 0 is considered to be null
        Self {
            counter: 1,
            free: VecDeque::new()
        }
    }

    /// Get a next object ID. It either gets a new counted ID, or uses an already freed one.
    /// 
    /// None means an ID is invalid.
    pub fn take(&mut self) -> Option<ObjectId> {
        if let Some(free_id) = self.free.pop_front() {
            Some(free_id)
        } else {
            let current = self.counter;
        
            if self.counter < u32::MAX {
                self.counter += 1;
                Some(current)
            } else {
                None
            }
        }
    }

    /// Free an existing object ID.
    /// 
    /// This will not check if the object is already freed, so double freeing is possible.
    pub fn free(&mut self, id: ObjectId) {
        if id != 0 {
            self.free.push_back(id);
        }
    }
}

macro_rules! impl_object_handle {
    ($for:ident) => {
        impl $for {
            pub fn id(&self) -> ObjectId {
                self.0
            }

            pub fn is_null(&self) -> bool {
                self.0 == 0
            }

            pub fn null() -> Self {
                Self(0)
            }
        }
    };
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct TextureId(ObjectId);
impl_object_handle!(TextureId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct BufferId(ObjectId);
impl_object_handle!(BufferId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct SamplerId(ObjectId);
impl_object_handle!(SamplerId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct ShaderId(ObjectId);
impl_object_handle!(ShaderId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct RPipelineId(ObjectId);
impl_object_handle!(RPipelineId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct BindGroupLayoutId(ObjectId);
impl_object_handle!(BindGroupLayoutId);

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct PipelineLayoutId(ObjectId);
impl_object_handle!(PipelineLayoutId);

/// A wgpu buffer reference with a specific slice range
#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct BufferSlice {
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) offset: u64,
    pub(crate) size: Option<NonZeroU64>
}

/// A wgpu texture which combines a texture and a view
#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct Texture {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

impl Texture {
    pub(crate) fn new(texture: wgpu::Texture) -> Self {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        
        Self {
            texture,
            view
        }
    }
}

impl BufferSlice {
    pub(crate) fn new_slice(buffer: wgpu::Buffer, offset: u64, size: Option<NonZeroU64>) -> Option<Self> {
        if offset >= buffer.size() || size.map(|s| s.get()).unwrap_or(0) > buffer.size() {
            return None;
        }
        
        Some(Self {
            buffer,
            offset,
            size
        })
    }
    
    pub(crate) fn new(buffer: wgpu::Buffer) -> Self {
        Self {
            buffer, 
            offset: 0, 
            size: None
        }
    }

    /// Slice this buffer into a new one
    pub(crate) fn slice(&self, offset: u64, size: Option<NonZeroU64>) -> Option<Self> {
        Self::new_slice(self.buffer.clone(), offset, size)
    }

    /// Convert this buffer into a wgpu slice
    pub(crate) fn to_slice(&self) -> wgpu::BufferSlice<'_> {
        match self.size {
            Some(size) => self.buffer.slice(self.offset..size.get()),
            None => self.buffer.slice(self.offset..)
        }        
    }
}

impl From<wgpu::Buffer> for BufferSlice {
    fn from(value: wgpu::Buffer) -> Self {
        Self::new(value)
    }
}

/// General object storage
pub(crate) struct ObjectStorage {
    id_pool: ObjectIDPool,

    /// Surface textures are simply reserved handles
    surface_textures: HashMap<ObjectId, ()>,

    textures: HashMap<ObjectId, Texture>,
    buffers: HashMap<ObjectId, BufferSlice>,
    samplers: HashMap<ObjectId, wgpu::Sampler>,
    shaders: HashMap<ObjectId, wgpu::ShaderModule>,
    rpipelines: HashMap<ObjectId, wgpu::RenderPipeline>,
    pipeline_layouts: HashMap<ObjectId, wgpu::PipelineLayout>,
    bind_group_layouts: HashMap<ObjectId, wgpu::BindGroupLayout>,

    bind_groups: HashMap<BindGroupKey, wgpu::BindGroup>,
    bind_group_registry: BindGroupRegistry
}

impl ObjectStorage {
    pub fn new() -> Self {
        Self {
            id_pool: ObjectIDPool::new(),

            surface_textures: HashMap::new(),

            textures: HashMap::new(),
            buffers: HashMap::new(),
            samplers: HashMap::new(),
            shaders: HashMap::new(),
            rpipelines: HashMap::new(),
            pipeline_layouts: HashMap::new(),
            bind_group_layouts: HashMap::new(),

            bind_groups: HashMap::new(),
            bind_group_registry: BindGroupRegistry::new()
        }
    }

    /// Check if a bind group for the provided set of objects exists
    pub fn get_bind_group(&mut self, objects: &[(u32, ObjectId)]) -> Option<wgpu::BindGroup> {
        let key = self.bind_group_registry.get_bind_group(objects)?;

        self.bind_groups.get(&key).cloned()
    }

    /// Create a new bind group for the provided set of objects. Can fail if the bind group is already there.
    /// 
    /// It returns the same bind group back
    pub fn make_bind_group(&mut self, objects: &[(u32, ObjectId)], bg: wgpu::BindGroup) -> wgpu::BindGroup {
        if let Some(key) = self.bind_group_registry.create_bind_group(objects) {
            self.bind_groups.insert(key, bg.clone());
        }

        bg
    }

    /// Insert a new object into the provided object set and get a new ID (if possible)
    /// 
    /// If a new ID cannot be allocated - a null pointer is returned
    fn new_object<T>(id_pool: &mut ObjectIDPool, objects: &mut HashMap<ObjectId, T>, object: T) -> ObjectId {
        if let Some(id) = id_pool.take() {
            objects.insert(id, object);
            id
        } else {
            0
        }
    } 

    /// Get an existing object from an existing set if possible
    fn get_object<T: Clone>(objects: &mut HashMap<ObjectId, T>, id: ObjectId) -> Option<T> {
        objects.get(&id).cloned()
    }

    /// Remove an object under provided ID (if present) and free its underlying ID.
    /// 
    /// Returns [Some] if the operation was successful
    fn free_object<T>(registry: Option<&mut BindGroupRegistry>, id_pool: &mut ObjectIDPool, objects: &mut HashMap<ObjectId, T>, id: ObjectId) -> Option<T> {
        if let Some(obj) = objects.remove(&id) {
            id_pool.free(id);

            if let Some(registry) = registry {
                registry.resource_destroyed(id);
            }

            Some(obj)
        } else {
            None
        }
    }

    /// Reserve a new surface texture
    /// 
    /// Surface textures are abstract texture handles that map to surfaces, rather than actual textures. They'
    pub fn new_surface_texture(&mut self) -> TextureId {
        TextureId(
            Self::new_object(&mut self.id_pool, &mut self.surface_textures, ())
        )
    }

    pub fn new_texture(&mut self, texture: Texture) -> TextureId {
        TextureId(
            Self::new_object(&mut self.id_pool, &mut self.textures, texture)
        )
    }

    pub fn new_buffer(&mut self, buffer: BufferSlice) -> BufferId {
        BufferId(
            Self::new_object(&mut self.id_pool, &mut self.buffers, buffer)
        )
    }

    pub fn new_sampler(&mut self, sampler: wgpu::Sampler) -> SamplerId {
        SamplerId(
            Self::new_object(&mut self.id_pool, &mut self.samplers, sampler)
        )
    }

    pub fn new_shader(&mut self, shader: wgpu::ShaderModule) -> ShaderId {
        ShaderId(
            Self::new_object(&mut self.id_pool, &mut self.shaders, shader)
        )
    }

    pub fn new_rpipeline(&mut self, pipeline: wgpu::RenderPipeline) -> RPipelineId {
        RPipelineId(
            Self::new_object(&mut self.id_pool, &mut self.rpipelines, pipeline)
        )
    }

    pub fn new_bind_group_layout(&mut self, bind_group_layout: wgpu::BindGroupLayout) -> BindGroupLayoutId {
        BindGroupLayoutId(
            Self::new_object(&mut self.id_pool, &mut self.bind_group_layouts, bind_group_layout)
        )
    }

    pub fn new_pipeline_layout(&mut self, pipeline_layout: wgpu::PipelineLayout) -> PipelineLayoutId {
        PipelineLayoutId(
            Self::new_object(&mut self.id_pool, &mut self.pipeline_layouts, pipeline_layout)
        )
    }

    pub fn get_texture(&self, id: TextureId) -> Option<&Texture> {
        self.textures.get(&id.id())
    }

    pub fn get_texture_view(&self, id: TextureId) -> Option<wgpu::TextureView> {
        self.textures.get(&id.id()).map(|t| t.view.clone())
    }

    pub fn get_buffer(&self, id: BufferId) -> Option<&BufferSlice> {
        self.buffers.get(&id.id())
    }

    pub fn get_sampler(&self, id: SamplerId) -> Option<&wgpu::Sampler> {
        self.samplers.get(&id.id())
    }

    pub fn get_shader(&self, id: ShaderId) -> Option<&wgpu::ShaderModule> {
        self.shaders.get(&id.id())
    }

    pub fn get_rpipeline(&self, id: RPipelineId) -> Option<&wgpu::RenderPipeline> {
        self.rpipelines.get(&id.id())
    }

    pub fn get_bind_group_layout(&self, id: BindGroupLayoutId) -> Option<&wgpu::BindGroupLayout> {
        self.bind_group_layouts.get(&id.id())
    }

    pub fn get_pipeline_layout(&self, id: PipelineLayoutId) -> Option<&wgpu::PipelineLayout> {
        self.pipeline_layouts.get(&id.id())
    }

    pub fn free_texture(&mut self, id: TextureId) -> Option<Texture> {
        Self::free_object(Some(&mut self.bind_group_registry), &mut self.id_pool, &mut self.textures, id.id())
    }

    pub fn free_buffer(&mut self, id: BufferId) -> Option<BufferSlice> {
        Self::free_object(Some(&mut self.bind_group_registry), &mut self.id_pool, &mut self.buffers, id.id())
    }

    pub fn free_sampler(&mut self, id: SamplerId) -> Option<wgpu::Sampler> {
        Self::free_object(Some(&mut self.bind_group_registry), &mut self.id_pool, &mut self.samplers, id.id())
    }

    pub fn free_shader(&mut self, id: ShaderId) -> Option<wgpu::ShaderModule> {
        Self::free_object(None, &mut self.id_pool, &mut self.shaders, id.id())
    }

    pub fn free_rpipeline(&mut self, id: RPipelineId) -> Option<wgpu::RenderPipeline> {
        Self::free_object(None, &mut self.id_pool, &mut self.rpipelines, id.id())
    }
    
    pub fn  free_surface_texture(&mut self, id: TextureId) {
        Self::free_object(None, &mut self.id_pool, &mut self.surface_textures, id.id());
    }

    pub fn  free_bind_group_layout(&mut self, id: BindGroupLayoutId) {
        Self::free_object(None, &mut self.id_pool, &mut self.bind_group_layouts, id.id());
    }

    pub fn free_pipeline_layout(&mut self, id: PipelineLayoutId) {
        Self::free_object(None, &mut self.id_pool, &mut self.pipeline_layouts, id.id());
    }
}

/// An abstract registry that keeps track of bind groups and their resources
struct BindGroupRegistry {
    /// Bind groups mapping to their resources
    bind_group_to_res: HashMap<BindGroupKey, Vec<ObjectId>>,

    /// Resources mapping to their bind group
    res_to_bind_groups: HashMap<ObjectId, Vec<BindGroupKey>>,

    resource_key_cache: Vec<(u32, ObjectId)>
}

impl BindGroupRegistry {
    fn new() -> Self {
        Self {
            bind_group_to_res: HashMap::new(),
            res_to_bind_groups: HashMap::new(),

            resource_key_cache: Vec::new()
        }
    }

    /// Turn a list of resources into a bind group key
    fn make_bind_group_key(&mut self, resources: &[(u32, ObjectId)]) -> BindGroupKey {
        let mut hasher = DefaultHasher::new();

        self.resource_key_cache.clear();
        self.resource_key_cache.extend_from_slice(resources);

        // Sort by binding slots
        self.resource_key_cache.sort_by_key(|r| r.0);

        for res in self.resource_key_cache.iter().copied() {
            res.hash(&mut hasher);
        }

        hasher.finish()
    }

    /// Check if these resources have a bind group
    pub fn bind_group_exists(&mut self, bg_key: BindGroupKey) -> bool {
        self.bind_group_to_res.contains_key(&bg_key)
    }

    /// Count how many bind groups an object has
    pub fn resource_bind_groups(&self, id: ObjectId) -> Option<usize> {
        self.res_to_bind_groups.get(&id).map(|v| v.len())
    }

    /// Count how many resources a bind group has
    pub fn bind_group_resources(&self, id: BindGroupKey) -> Option<usize> {
        self.bind_group_to_res.get(&id).map(|v| v.len())
    }

    /// Get an existing bind group from the provided list of resources
    pub fn get_bind_group(&mut self, resources: &[(u32, ObjectId)]) -> Option<BindGroupKey> {
        let bg_key = self.make_bind_group_key(resources);

        if self.bind_group_to_res.contains_key(&bg_key) {
            Some(bg_key)
        } else {
            None
        }
    }

    pub fn create_bind_group(&mut self, resources: &[(u32, ObjectId)]) -> Option<BindGroupKey> {
        let bg_key = self.make_bind_group_key(resources);

        if self.bind_group_to_res.contains_key(&bg_key) {
            return None;
        }
        
        // Create a bind group ref
        self.bind_group_to_res.insert(bg_key, resources.iter().map(|(_, res)| res).copied().collect());
        for (_, res) in resources.iter().copied() {

            self.res_to_bind_groups.entry(res)
                .or_insert(Vec::with_capacity(4))
                .push(bg_key);
        }

        Some(bg_key)
    }

    /// When a resource is destroyed - its related bind groups must be destroyed.
    /// 
    /// The returned vector is a list of bind groups to destroy
    pub fn resource_destroyed(&mut self, resource: ObjectId) -> Option<Vec<BindGroupKey>> {

        // The plan is the following:
        // 1. We need to remove all bind groups that reference that resource
        // 2. All remaining resources should stop referencing those removed bind groups
        // 3. Destroy the resource entry itself

        // Collect all affected by this resource bind groups        
        let affected_bgs: Vec<BindGroupKey> = match self.res_to_bind_groups.remove(&resource) {
            Some(affected_bgs) => affected_bgs,
            None => return None
        };

        // Now we need to remove any connections from other resources to these bind groups

        // Iterate over each bind group
        for bg_key in affected_bgs.iter().copied() {

            // Remove our bind group and collect its affected resources
            let bg_resources = match self.bind_group_to_res.remove(&bg_key) {
                Some(bg) => bg,
                None => continue
            };

            // For each resource in that bind group
            for res_id in bg_resources {

                // Get a list of bind groups that this resource references
                if let Some(bgs) = self.res_to_bind_groups.get_mut(&res_id) {
                    
                    // If that bind group is present in that resource's list - remove it
                    if let Some(bg_ind) = bgs.iter().position(|bg| *bg == bg_key) {
                        bgs.swap_remove(bg_ind);
                    }
                }
                    
            }
        }

        // Return all affected by this resource bind groups
        Some(affected_bgs)
    }
}

#[cfg(test)]
mod tests {
    use crate::{ObjectId, object::BindGroupRegistry};


    #[test]
    fn test_bg_registry() {
        
        let mut next_object_id = {
            let mut object_id = 1..ObjectId::MAX;
            move || object_id.next().unwrap()
        };

        let mut reg = BindGroupRegistry::new();

        let texture1 = (next_object_id)();
        let texture2 = (next_object_id)();
        let sampler1 = (next_object_id)();
        
        let buffer1 = (next_object_id)();
        let buffer2 = (next_object_id)();


        // Let's create a bind group
        let bg1 = reg.create_bind_group(&[(0, texture1), (1, texture2), (2, sampler1)]).unwrap();
        assert!(reg.bind_group_exists(bg1));
        assert_eq!(reg.get_bind_group(&[(0, texture1), (1, texture2), (2, sampler1)]), Some(bg1));
        assert_eq!(reg.get_bind_group(&[(1, texture2), (0, texture1), (2, sampler1)]), Some(bg1));

        // We cannot create it again
        assert!(reg.create_bind_group(&[(0, texture1), (1, texture2), (2, sampler1)]).is_none());

        // Even if we reorder resource handles
        assert!(reg.create_bind_group(&[(1, texture2), (0, texture1), (2, sampler1)]).is_none());

        // Our bind group has 3 resources
        assert_eq!(reg.bind_group_resources(bg1).unwrap(), 3);

        // But, we can bind under different slot
        let bg2 = reg.create_bind_group(&[(0, texture1), (3, texture2), (2, sampler1)]).unwrap();
        assert_ne!(bg1, bg2);
    
        // And each of the resources has now 2 bind groups
        for res in &[texture1, texture2, sampler1] {
            assert_eq!(reg.resource_bind_groups(*res).unwrap(), 2);
        }

        // Let's create another bind group
        let bg3 = reg.create_bind_group(&[(0, buffer1), (1, texture1), (2, texture2)]).unwrap();
        
        // Now our textures have 3 bind groups
        assert_eq!(reg.resource_bind_groups(buffer1).unwrap(), 1);
        assert_eq!(reg.resource_bind_groups(texture1).unwrap(), 3);
        assert_eq!(reg.resource_bind_groups(texture2).unwrap(), 3);
        

        // But it takes only one resource to invalidate everything. We'll remove our sampler.
        let bgs = reg.resource_destroyed(sampler1).unwrap();
        assert_eq!(bgs.len(), 2);
        assert!(bgs.contains(&bg1));
        assert!(bgs.contains(&bg2));

        // Our bind groups no longer exist
        assert!(!reg.bind_group_exists(bg1));
        assert!(!reg.bind_group_exists(bg2));

        // Our sampler bind group is gone, but, textures are still there
        assert_eq!(reg.resource_bind_groups(sampler1), None);
        assert_eq!(reg.resource_bind_groups(texture1).unwrap(), 1);
        assert_eq!(reg.resource_bind_groups(texture1).unwrap(), 1);

        // And our third bind group
        assert!(reg.bind_group_exists(bg3));
    }
}