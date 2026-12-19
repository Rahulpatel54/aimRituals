use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{AsBindGroup, AsBindGroupShaderType, ShaderType};
use bevy::render::texture::GpuImage;
use bevy::shader::{Shader, ShaderRef};

pub const ENTITY_FAST_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("448d88f1-8b2c-4633-9f9b-2d4f0a9a1003");

/// GPU uniform block for ultra-lightweight analytical shading of targets & viewmodel.
#[derive(Clone, Default, Debug, ShaderType)]
pub struct EntityFastUniform {
    pub base_color: Vec4,
    pub emissive: Vec4,
    pub lighting: Vec4,
    pub light_dir: Vec4,
}

/// Zero-PBR, zero-shadow, zero-cluster-light material for 3D targets and the pistol viewmodel.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[uniform(0, EntityFastUniform)]
pub struct EntityFastMaterial {
    pub uniform: EntityFastUniform,
}

impl EntityFastMaterial {
    /// Default key light direction matching the arena half-Lambert sun vector.
    pub const DEFAULT_LIGHT_DIR: Vec4 = Vec4::new(0.42, 0.82, 0.39, 0.0);

    pub fn new(base_color: Color, emissive: LinearRgba, lighting: Vec4) -> Self {
        let e = emissive.to_vec4();
        Self {
            uniform: EntityFastUniform {
                base_color: base_color.to_linear().to_vec4(),
                emissive: Vec4::new(e.x, e.y, e.z, 0.0),
                lighting,
                light_dir: Self::DEFAULT_LIGHT_DIR,
            },
        }
    }
}

impl AsBindGroupShaderType<EntityFastUniform> for EntityFastMaterial {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> EntityFastUniform {
        self.uniform.clone()
    }
}

impl Material for EntityFastMaterial {
    fn fragment_shader() -> ShaderRef {
        ENTITY_FAST_SHADER_HANDLE.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_oit() -> bool {
        false
    }
}
