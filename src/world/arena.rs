use std::f32::consts::FRAC_PI_2;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    AsBindGroup, AsBindGroupShaderType, CompareFunction, Extent3d, RenderPipelineDescriptor,
    ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::render::texture::GpuImage;
use bevy::shader::{Shader, ShaderDefVal, ShaderRef};

use crate::camera::PlayerCamera;
use crate::core::performance::PerformanceSettings;

pub const ARENA_FAST_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("448d88f1-8b2c-4633-9f9b-2d4f0a9a1001");
pub const SKY_BACKDROP_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("448d88f1-8b2c-4633-9f9b-2d4f0a9a1002");

/// Configurable dimensions for the procedural 3D training arena (in meters).
#[derive(Resource, Debug, Clone, Copy)]
pub struct ArenaConfig {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    pub wall_thickness: f32,
    pub eye_height: f32,
}

impl Default for ArenaConfig {
    fn default() -> Self {
        Self {
            width: 24.0,
            depth: 24.0,
            height: 8.0,
            wall_thickness: 0.5,
            eye_height: 1.7,
        }
    }
}

/// Boundaries within the arena where targets are allowed to spawn.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SpawnZone {
    pub min: Vec3,
    pub max: Vec3,
}

impl ArenaConfig {
    /// Computes the default forward target spawn zone in front of the player.
    pub fn default_spawn_zone(&self) -> SpawnZone {
        let half_w = (self.width * 0.5) - 2.0;
        let min_z = -(self.depth * 0.5) + 2.0;
        let max_z = -2.0;
        SpawnZone {
            min: Vec3::new(-half_w, 0.8, min_z),
            max: Vec3::new(half_w, (self.height - 1.5).max(1.5), max_z),
        }
    }
}

impl SpawnZone {
    /// Returns `true` if `point` lies inside the spawn zone bounds.
    pub fn contains(&self, point: Vec3) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
            && point.z >= self.min.z
            && point.z <= self.max.z
    }

    /// Returns the center point of the spawn zone.
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Returns `(inset_min, inset_max)` clamped cleanly inside the spawn zone with padding `radius`.
    #[inline]
    pub fn inset(&self, radius: f32) -> (Vec3, Vec3) {
        let pad = radius.max(0.05);
        let center = self.center();
        let min_x = (self.min.x + pad).min(center.x);
        let min_y = (self.min.y + pad).min(center.y);
        let min_z = (self.min.z + pad).min(center.z);
        let max_x = (self.max.x - pad).max(min_x);
        let max_y = (self.max.y - pad).max(min_y);
        let max_z = (self.max.z - pad).max(min_z);
        (
            Vec3::new(min_x, min_y, min_z),
            Vec3::new(max_x, max_y, max_z),
        )
    }
}

/// Arena surface color palettes (Obsidian, Graybox Cool/Warm variants, and Cyber Violet).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ArenaThemePreset {
    Obsidian,
    GrayboxCool,
    GrayboxWarm,
    #[default]
    CyberViolet,
}

impl ArenaThemePreset {
    pub const ALL: [Self; 4] = [
        Self::Obsidian,
        Self::GrayboxCool,
        Self::GrayboxWarm,
        Self::CyberViolet,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::GrayboxCool => "graybox_cool",
            Self::GrayboxWarm => "graybox_warm",
            Self::CyberViolet => "cyber_violet",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian Dark",
            Self::GrayboxCool => "Studio Gray (Cool)",
            Self::GrayboxWarm => "Clay Studio (Warm)",
            Self::CyberViolet => "Cyber Violet",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "obsidian" | "1" => Some(Self::Obsidian),
            "graybox_cool" | "graybox" | "2" => Some(Self::GrayboxCool),
            "graybox_warm" | "clay" | "3" => Some(Self::GrayboxWarm),
            "cyber_violet" | "violet" | "4" => Some(Self::CyberViolet),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Obsidian => Self::GrayboxCool,
            Self::GrayboxCool => Self::GrayboxWarm,
            Self::GrayboxWarm => Self::CyberViolet,
            Self::CyberViolet => Self::Obsidian,
        }
    }

    fn palette(self) -> ArenaPalette {
        match self {
            Self::Obsidian => ArenaPalette {
                floor: Color::srgb_u8(20, 25, 36),
                wall: Color::srgb_u8(25, 31, 45),
                ceiling: Color::srgb_u8(16, 20, 30),
                secondary_line: Color::srgb_u8(46, 59, 84),
                accent: Color::srgb_u8(56, 189, 248),
                sky_zenith: Color::srgb_u8(11, 16, 30),
                sky_horizon: Color::srgb_u8(30, 44, 72),
            },
            Self::GrayboxCool => ArenaPalette {
                floor: Color::srgb_u8(178, 186, 196),
                wall: Color::srgb_u8(198, 205, 214),
                ceiling: Color::srgb_u8(162, 171, 184),
                secondary_line: Color::srgb_u8(136, 147, 161),
                accent: Color::srgb_u8(37, 99, 235),
                sky_zenith: Color::srgb_u8(84, 134, 198),
                sky_horizon: Color::srgb_u8(188, 208, 230),
            },
            Self::GrayboxWarm => ArenaPalette {
                floor: Color::srgb_u8(204, 195, 182),
                wall: Color::srgb_u8(219, 211, 200),
                ceiling: Color::srgb_u8(188, 179, 167),
                secondary_line: Color::srgb_u8(152, 142, 129),
                accent: Color::srgb_u8(217, 119, 6),
                sky_zenith: Color::srgb_u8(118, 152, 188),
                sky_horizon: Color::srgb_u8(224, 214, 198),
            },
            Self::CyberViolet => ArenaPalette {
                floor: Color::srgb_u8(15, 11, 25),
                wall: Color::srgb_u8(23, 18, 39),
                ceiling: Color::srgb_u8(12, 9, 21),
                secondary_line: Color::srgb_u8(54, 38, 92),
                accent: Color::srgb_u8(217, 70, 239),
                sky_zenith: Color::srgb_u8(11, 8, 24),
                sky_horizon: Color::srgb_u8(48, 26, 84),
            },
        }
    }
}

/// Analytical surface patterns (Pure/Grid/Checker = 0 texture fetches; Concrete = 16 KB R8 noise).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ArenaPatternPreset {
    PureColor,
    #[default]
    GridTiles,
    Checkerboard,
    ConcreteTiles,
}

impl ArenaPatternPreset {
    pub const ALL: [Self; 4] = [
        Self::PureColor,
        Self::GridTiles,
        Self::Checkerboard,
        Self::ConcreteTiles,
    ];

    pub const fn shader_id(self) -> f32 {
        match self {
            Self::PureColor => 0.0,
            Self::GridTiles => 1.0,
            Self::Checkerboard => 2.0,
            Self::ConcreteTiles => 3.0,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::PureColor => "pure_color",
            Self::GridTiles => "grid_tiles",
            Self::Checkerboard => "checkerboard",
            Self::ConcreteTiles => "concrete_tiles",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PureColor => "Pure Solid",
            Self::GridTiles => "Grid Tiles",
            Self::Checkerboard => "Checkerboard",
            Self::ConcreteTiles => "Concrete Tiles",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pure_color" | "pure" | "solid" => Some(Self::PureColor),
            "grid_tiles" | "grid" => Some(Self::GridTiles),
            "checkerboard" | "checker" => Some(Self::Checkerboard),
            "concrete_tiles" | "concrete" => Some(Self::ConcreteTiles),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::PureColor => Self::GridTiles,
            Self::GridTiles => Self::Checkerboard,
            Self::Checkerboard => Self::ConcreteTiles,
            Self::ConcreteTiles => Self::PureColor,
        }
    }
}

/// Arena room enclosure modes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ArenaEnclosurePreset {
    #[default]
    OpenCurb,
    OpenVoid,
    Enclosed,
}

impl ArenaEnclosurePreset {
    pub const ALL: [Self; 3] = [Self::OpenCurb, Self::OpenVoid, Self::Enclosed];

    pub const fn id(self) -> &'static str {
        match self {
            Self::OpenCurb => "open_curb",
            Self::OpenVoid => "open_void",
            Self::Enclosed => "enclosed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenCurb => "Open Sky + Low Curb",
            Self::OpenVoid => "Open Horizon",
            Self::Enclosed => "Enclosed Room",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "open_curb" | "curb" => Some(Self::OpenCurb),
            "open_void" | "void" => Some(Self::OpenVoid),
            "enclosed" | "room" => Some(Self::Enclosed),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::OpenCurb => Self::OpenVoid,
            Self::OpenVoid => Self::Enclosed,
            Self::Enclosed => Self::OpenCurb,
        }
    }
}

/// Pure analytical solid-gradient sky color variants (0 MB texture VRAM).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ArenaSkyPreset {
    #[default]
    SolidTheme,
    SolidObsidian,
    SolidTwilight,
    SolidDaylight,
    SolidWarmDusk,
}

impl ArenaSkyPreset {
    pub const ALL: [Self; 5] = [
        Self::SolidTheme,
        Self::SolidObsidian,
        Self::SolidTwilight,
        Self::SolidDaylight,
        Self::SolidWarmDusk,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::SolidTheme => "solid_theme",
            Self::SolidObsidian => "solid_obsidian",
            Self::SolidTwilight => "solid_twilight",
            Self::SolidDaylight => "solid_daylight",
            Self::SolidWarmDusk => "solid_warm_dusk",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SolidTheme => "Match Active Theme",
            Self::SolidObsidian => "Obsidian Slate",
            Self::SolidTwilight => "Twilight Indigo",
            Self::SolidDaylight => "Soft Daylight Mist",
            Self::SolidWarmDusk => "Warm Dusk Horizon",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "solid_theme" | "theme" => Some(Self::SolidTheme),
            "solid_obsidian" | "obsidian" => Some(Self::SolidObsidian),
            "solid_twilight" | "twilight" => Some(Self::SolidTwilight),
            "solid_daylight" | "daylight" => Some(Self::SolidDaylight),
            "solid_warm_dusk" | "dusk" => Some(Self::SolidWarmDusk),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::SolidTheme => Self::SolidObsidian,
            Self::SolidObsidian => Self::SolidTwilight,
            Self::SolidTwilight => Self::SolidDaylight,
            Self::SolidDaylight => Self::SolidWarmDusk,
            Self::SolidWarmDusk => Self::SolidTheme,
        }
    }

    fn gradient_colors(self, palette: ArenaPalette) -> (Color, Color, Vec4) {
        let mut accent = palette.accent.to_linear().to_vec4();
        match self {
            Self::SolidTheme => {
                accent.w = 0.08;
                (palette.sky_zenith, palette.sky_horizon, accent)
            }
            Self::SolidObsidian => {
                accent.w = 0.04;
                (
                    Color::srgb_u8(9, 13, 24),
                    Color::srgb_u8(24, 34, 56),
                    accent,
                )
            }
            Self::SolidTwilight => {
                let glow = Color::srgb_u8(124, 58, 237).to_linear().to_vec4();
                (
                    Color::srgb_u8(16, 11, 36),
                    Color::srgb_u8(54, 38, 92),
                    Vec4::new(glow.x, glow.y, glow.z, 0.12),
                )
            }
            Self::SolidDaylight => {
                let glow = Color::srgb_u8(191, 219, 254).to_linear().to_vec4();
                (
                    Color::srgb_u8(72, 130, 189),
                    Color::srgb_u8(207, 226, 245),
                    Vec4::new(glow.x, glow.y, glow.z, 0.08),
                )
            }
            Self::SolidWarmDusk => {
                let glow = Color::srgb_u8(249, 115, 22).to_linear().to_vec4();
                (
                    Color::srgb_u8(20, 25, 54),
                    Color::srgb_u8(148, 76, 56),
                    Vec4::new(glow.x, glow.y, glow.z, 0.14),
                )
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ArenaPalette {
    floor: Color,
    wall: Color,
    ceiling: Color,
    secondary_line: Color,
    accent: Color,
    sky_zenith: Color,
    sky_horizon: Color,
}

/// Curated target color themes tuned for high contrast in dark and bright arena environments.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TargetColorPreset {
    #[default]
    AutoContrast,
    NeonViolet,
    CrimsonCobalt,
    SolarAmber,
}

impl TargetColorPreset {
    pub const ALL: [Self; 4] = [
        Self::AutoContrast,
        Self::NeonViolet,
        Self::CrimsonCobalt,
        Self::SolarAmber,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::AutoContrast => "auto",
            Self::NeonViolet => "neon_violet",
            Self::CrimsonCobalt => "crimson_cobalt",
            Self::SolarAmber => "solar_amber",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::AutoContrast => "Auto (Match Arena Contrast)",
            Self::NeonViolet => "Neon Violet & Cyan (Dark Arenas)",
            Self::CrimsonCobalt => "Crimson & Cobalt (Light Arenas)",
            Self::SolarAmber => "Tactical Amber & Emerald (Universal)",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "auto_contrast" => Some(Self::AutoContrast),
            "neon_violet" | "violet" | "magenta" => Some(Self::NeonViolet),
            "crimson_cobalt" | "crimson" | "light" => Some(Self::CrimsonCobalt),
            "solar_amber" | "amber" | "gold" => Some(Self::SolarAmber),
            _ => None,
        }
    }

    /// Resolves effective `(primary_base, secondary_base)` sRGB colors for the given arena theme.
    pub const fn resolve_colors(self, arena: ArenaThemePreset) -> (Color, Color) {
        let resolved = match self {
            Self::AutoContrast => match arena {
                ArenaThemePreset::Obsidian | ArenaThemePreset::CyberViolet => Self::NeonViolet,
                ArenaThemePreset::GrayboxCool | ArenaThemePreset::GrayboxWarm => {
                    Self::CrimsonCobalt
                }
            },
            other => other,
        };
        match resolved {
            Self::AutoContrast | Self::NeonViolet => (
                Color::srgb(0.851, 0.275, 0.937),
                Color::srgb(0.024, 0.714, 0.831),
            ),
            Self::CrimsonCobalt => (
                Color::srgb(0.863, 0.149, 0.149),
                Color::srgb(0.114, 0.306, 0.847),
            ),
            Self::SolarAmber => (
                Color::srgb(0.961, 0.620, 0.043),
                Color::srgb(0.063, 0.725, 0.506),
            ),
        }
    }

    /// Computes primary and secondary linear emissive tint scaled by `lighting`.
    pub fn resolve_emissives(
        self,
        arena: ArenaThemePreset,
        lighting: crate::core::performance::LightingQuality,
    ) -> (LinearRgba, LinearRgba) {
        use crate::core::performance::LightingQuality;
        let boost = match lighting {
            LightingQuality::VeryLow | LightingQuality::Low => {
                return (LinearRgba::BLACK, LinearRgba::BLACK);
            }
            LightingQuality::Medium => 0.42,
            LightingQuality::High => 0.56,
        };
        let (p, s) = self.resolve_colors(arena);
        let pv = p.to_linear().to_vec4() * boost;
        let sv = s.to_linear().to_vec4() * boost;
        (
            LinearRgba::rgb(pv.x, pv.y, pv.z),
            LinearRgba::rgb(sv.x, sv.y, sv.z),
        )
    }
}

/// Active runtime Option B arena, target theme & solid-sky customization settings.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ArenaCustomization {
    pub theme: ArenaThemePreset,
    pub pattern: ArenaPatternPreset,
    pub enclosure: ArenaEnclosurePreset,
    pub sky: ArenaSkyPreset,
    pub target_color: TargetColorPreset,
}

#[derive(Clone, Default, Debug, ShaderType)]
pub struct ArenaFastUniform {
    pub params: Vec4,
    pub bounds_ao: Vec4,
    pub base_color: Vec4,
    pub secondary_color: Vec4,
    pub accent_color: Vec4,
    pub lighting: Vec4,
}

#[derive(Eq, PartialEq, Hash, Clone)]
pub struct ArenaPipelineKey {
    pub pattern_id: u8,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(ArenaPipelineKey)]
#[uniform(0, ArenaFastUniform)]
pub struct ArenaFastMaterial {
    pub uniform: ArenaFastUniform,
    #[texture(1)]
    #[sampler(2)]
    pub noise_texture: Handle<Image>,
}

impl From<&ArenaFastMaterial> for ArenaPipelineKey {
    fn from(mat: &ArenaFastMaterial) -> Self {
        Self {
            pattern_id: (mat.uniform.params.x + 0.5) as u8,
        }
    }
}

impl AsBindGroupShaderType<ArenaFastUniform> for ArenaFastMaterial {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> ArenaFastUniform {
        self.uniform.clone()
    }
}

impl Material for ArenaFastMaterial {
    fn fragment_shader() -> ShaderRef {
        ARENA_FAST_SHADER_HANDLE.into()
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

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(frag) = &mut descriptor.fragment {
            let pattern_def = match key.bind_group_data.pattern_id {
                1 => "PATTERN_GRID",
                2 => "PATTERN_CHECKER",
                3 => "PATTERN_CONCRETE",
                _ => "PATTERN_SOLID",
            };
            frag.shader_defs
                .push(ShaderDefVal::Bool(pattern_def.into(), true));
        }
        Ok(())
    }
}

#[derive(Clone, Default, Debug, ShaderType)]
pub struct SkyBackdropUniform {
    pub zenith_color: Vec4,
    pub horizon_color: Vec4,
    pub accent_color: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[uniform(0, SkyBackdropUniform)]
pub struct SkyBackdropMaterial {
    pub uniform: SkyBackdropUniform,
}

impl AsBindGroupShaderType<SkyBackdropUniform> for SkyBackdropMaterial {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> SkyBackdropUniform {
        self.uniform.clone()
    }
}

impl Material for SkyBackdropMaterial {
    fn fragment_shader() -> ShaderRef {
        SKY_BACKDROP_SHADER_HANDLE.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        // Render after Opaque3d geometry so Early-Z discards occluded sky pixels completely.
        AlphaMode::Blend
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

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(frag) = &mut descriptor.fragment
            && let Some(Some(target)) = frag.targets.get_mut(0)
        {
            target.blend = None;
        }
        if let Some(ds) = &mut descriptor.depth_stencil {
            ds.depth_write_enabled = Some(false);
            ds.depth_compare = Some(CompareFunction::GreaterEqual);
        }
        Ok(())
    }
}

/// Marker component for static arena geometry.
#[derive(Component)]
pub struct ArenaGeometry;

#[derive(Component)]
pub struct ArenaFloor;

#[derive(Component)]
pub struct ArenaCeiling;

#[derive(Component)]
pub enum ArenaWallSide {
    Back,
    Front,
    Left,
    Right,
}

#[derive(Component)]
pub struct SkyBackdropCube;

/// Cached shader material handles for floor, walls, ceiling, and solid gradient sky.
#[derive(Resource, Debug, Clone)]
pub struct ArenaMaterials {
    pub floor: Handle<ArenaFastMaterial>,
    pub wall: Handle<ArenaFastMaterial>,
    pub ceiling: Handle<ArenaFastMaterial>,
    pub sky: Handle<SkyBackdropMaterial>,
}

fn build_tileable_noise_texture() -> Image {
    const SIZE: usize = 128;
    let mut data = vec![0u8; SIZE * SIZE];
    let tau = std::f32::consts::TAU;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let u = x as f32 / SIZE as f32;
            let v = y as f32 / SIZE as f32;
            let n1 = (u * tau * 3.0 + 0.4).sin() * (v * tau * 3.0 - 0.7).cos();
            let n2 = (u * tau * 7.0 - v * tau * 5.0).sin();
            let n3 = ((x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) & 255) as f32 / 255.0;
            let combined = 0.5 + 0.16 * n1 + 0.10 * n2 + (n3 - 0.5) * 0.42;
            data[y * SIZE + x] = (combined.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    let mut image = Image::new(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

fn build_inward_sky_box(half_size: f32) -> Mesh {
    let s = half_size;
    let positions = vec![
        [-s, -s, s],
        [s, -s, s],
        [s, s, s],
        [-s, s, s],
        [-s, -s, -s],
        [s, -s, -s],
        [s, s, -s],
        [-s, s, -s],
    ];
    let normals = vec![[0.0, 1.0, 0.0]; 8];
    let uvs = vec![[0.0, 0.0]; 8];
    let indices = vec![
        0, 2, 1, 0, 3, 2, 5, 7, 4, 5, 6, 7, 4, 3, 0, 4, 7, 3, 1, 6, 5, 1, 2, 6, 3, 6, 2, 3, 7, 6,
        4, 1, 5, 4, 0, 1,
    ];

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Spawns the single-sided inward arena shell, solid-gradient skybox, and target directional light.
#[allow(clippy::too_many_arguments)]
pub fn setup_arena(
    mut commands: Commands,
    config: Res<ArenaConfig>,
    custom: Res<ArenaCustomization>,
    perf: Option<Res<PerformanceSettings>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut arena_materials: ResMut<Assets<ArenaFastMaterial>>,
    mut sky_materials: ResMut<Assets<SkyBackdropMaterial>>,
) {
    let lighting = perf
        .as_ref()
        .map(|p| p.lighting_quality)
        .unwrap_or_default();
    let lit = lighting.is_lit();
    let palette = custom.theme.palette();
    let w = config.width;
    let d = config.depth;
    let h = config.height;

    let noise_tex = images.add(build_tileable_noise_texture());
    let mut unit_plane_mesh: Mesh = Plane3d::default().mesh().size(1.0, 1.0).into();
    unit_plane_mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    let unit_plane = meshes.add(unit_plane_mesh);
    let sky_mesh = meshes.add(build_inward_sky_box(120.0));

    let make_surface = |base: Color, role: f32| ArenaFastMaterial {
        uniform: ArenaFastUniform {
            params: Vec4::new(custom.pattern.shader_id(), role, 0.5, 0.032),
            bounds_ao: Vec4::new(w * 0.5, d * 0.5, h, 0.9),
            base_color: base.to_linear().to_vec4(),
            secondary_color: palette.secondary_line.to_linear().to_vec4(),
            accent_color: palette.accent.to_linear().to_vec4(),
            lighting: Vec4::new(if lit { 0.0 } else { 1.0 }, 0.85, 0.42, 0.64),
        },
        noise_texture: noise_tex.clone(),
    };

    let floor_mat = arena_materials.add(make_surface(palette.floor, 0.0));
    let wall_mat = arena_materials.add(make_surface(palette.wall, 1.0));
    let ceiling_mat = arena_materials.add(make_surface(palette.ceiling, 2.0));

    let (sky_zenith, sky_horizon, sky_accent) = custom.sky.gradient_colors(palette);
    let sky_mat = sky_materials.add(SkyBackdropMaterial {
        uniform: SkyBackdropUniform {
            zenith_color: sky_zenith.to_linear().to_vec4(),
            horizon_color: sky_horizon.to_linear().to_vec4(),
            accent_color: sky_accent,
        },
    });

    commands.insert_resource(ArenaMaterials {
        floor: floor_mat.clone(),
        wall: wall_mat.clone(),
        ceiling: ceiling_mat.clone(),
        sky: sky_mat.clone(),
    });

    // Single-sided inward planes (2 triangles per face = 12 triangles enclosed).
    commands.spawn((
        Mesh3d(unit_plane.clone()),
        MeshMaterial3d(floor_mat),
        Transform::from_scale(Vec3::new(w, 1.0, d)),
        ArenaGeometry,
        ArenaFloor,
    ));
    commands.spawn((
        Mesh3d(unit_plane.clone()),
        MeshMaterial3d(ceiling_mat),
        Transform::from_translation(Vec3::new(0.0, h, 0.0))
            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
            .with_scale(Vec3::new(w, 1.0, d)),
        if custom.enclosure == ArenaEnclosurePreset::Enclosed {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
        ArenaGeometry,
        ArenaCeiling,
    ));

    let wall_h = if custom.enclosure == ArenaEnclosurePreset::Enclosed {
        h
    } else {
        1.15
    };
    let wall_vis = if custom.enclosure == ArenaEnclosurePreset::OpenVoid {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };

    for (side, pos, rot, scale) in [
        (
            ArenaWallSide::Back,
            Vec3::new(0.0, wall_h * 0.5, -d * 0.5),
            Quat::from_rotation_x(FRAC_PI_2),
            Vec3::new(w, 1.0, wall_h),
        ),
        (
            ArenaWallSide::Front,
            Vec3::new(0.0, wall_h * 0.5, d * 0.5),
            Quat::from_rotation_x(-FRAC_PI_2),
            Vec3::new(w, 1.0, wall_h),
        ),
        (
            ArenaWallSide::Left,
            Vec3::new(-w * 0.5, wall_h * 0.5, 0.0),
            Quat::from_rotation_z(-FRAC_PI_2),
            Vec3::new(wall_h, 1.0, d),
        ),
        (
            ArenaWallSide::Right,
            Vec3::new(w * 0.5, wall_h * 0.5, 0.0),
            Quat::from_rotation_z(FRAC_PI_2),
            Vec3::new(wall_h, 1.0, d),
        ),
    ] {
        commands.spawn((
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(wall_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(scale),
            wall_vis,
            ArenaGeometry,
            side,
        ));
    }

    commands.spawn((
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::from_xyz(0.0, config.eye_height, 6.0),
        if custom.enclosure == ArenaEnclosurePreset::Enclosed {
            Visibility::Hidden
        } else {
            Visibility::Visible
        },
        SkyBackdropCube,
    ));

    tracing::info!(
        theme = custom.theme.label(),
        pattern = custom.pattern.label(),
        enclosure = custom.enclosure.label(),
        sky = custom.sky.label(),
        "Analytical shader arena spawned"
    );
}

#[allow(clippy::too_many_arguments)]
pub fn sync_arena_appearance(
    custom: Res<ArenaCustomization>,
    config: Res<ArenaConfig>,
    perf: Res<PerformanceSettings>,
    mats: Option<Res<ArenaMaterials>>,
    mut arena_materials: ResMut<Assets<ArenaFastMaterial>>,
    mut sky_materials: ResMut<Assets<SkyBackdropMaterial>>,
    mut last_applied: Local<Option<(ArenaCustomization, bool)>>,
) {
    let lit = perf.lighting_quality.is_lit();
    let cur = (*custom, lit);
    if *last_applied == Some(cur) && !config.is_changed() {
        return;
    }
    *last_applied = Some(cur);

    let Some(mats) = mats else {
        return;
    };

    let palette = custom.theme.palette();
    let bounds = Vec4::new(config.width * 0.5, config.depth * 0.5, config.height, 0.9);
    let secondary = palette.secondary_line.to_linear().to_vec4();
    let accent = palette.accent.to_linear().to_vec4();
    let lighting = Vec4::new(if lit { 0.0 } else { 1.0 }, 0.85, 0.42, 0.64);

    for (handle, base_col) in [
        (&mats.floor, palette.floor),
        (&mats.wall, palette.wall),
        (&mats.ceiling, palette.ceiling),
    ] {
        if let Some(mut mat) = arena_materials.get_mut(handle) {
            mat.uniform.params.x = custom.pattern.shader_id();
            mat.uniform.bounds_ao = bounds;
            mat.uniform.base_color = base_col.to_linear().to_vec4();
            mat.uniform.secondary_color = secondary;
            mat.uniform.accent_color = accent;
            mat.uniform.lighting = lighting;
        }
    }

    let (sky_zenith, sky_horizon, sky_accent) = custom.sky.gradient_colors(palette);
    if let Some(mut mat) = sky_materials.get_mut(&mats.sky) {
        mat.uniform.zenith_color = sky_zenith.to_linear().to_vec4();
        mat.uniform.horizon_color = sky_horizon.to_linear().to_vec4();
        mat.uniform.accent_color = sky_accent;
    }
}

type CeilingVisQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (
        With<ArenaCeiling>,
        Without<ArenaWallSide>,
        Without<SkyBackdropCube>,
    ),
>;

type WallSideQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ArenaWallSide,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<ArenaCeiling>, Without<SkyBackdropCube>),
>;

type SkyBackdropVisQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Visibility,
    (
        With<SkyBackdropCube>,
        Without<ArenaCeiling>,
        Without<ArenaWallSide>,
    ),
>;

pub fn sync_arena_enclosure_layout(
    custom: Res<ArenaCustomization>,
    config: Res<ArenaConfig>,
    mut ceil_q: CeilingVisQuery,
    mut wall_q: WallSideQuery,
    mut sky_q: SkyBackdropVisQuery,
    mut last_enclosure: Local<Option<ArenaEnclosurePreset>>,
) {
    if *last_enclosure == Some(custom.enclosure) && !config.is_changed() {
        return;
    }
    *last_enclosure = Some(custom.enclosure);

    let w = config.width;
    let d = config.depth;
    let h = config.height;

    if let Ok((mut tf, mut vis)) = ceil_q.single_mut() {
        tf.translation = Vec3::new(0.0, h, 0.0);
        tf.scale = Vec3::new(w, 1.0, d);
        *vis = if custom.enclosure == ArenaEnclosurePreset::Enclosed {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    let wall_h = if custom.enclosure == ArenaEnclosurePreset::Enclosed {
        h
    } else {
        1.15
    };
    let wall_vis = if custom.enclosure == ArenaEnclosurePreset::OpenVoid {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    for (side, mut tf, mut vis) in &mut wall_q {
        *vis = wall_vis;
        match side {
            ArenaWallSide::Back => {
                tf.translation = Vec3::new(0.0, wall_h * 0.5, -d * 0.5);
                tf.scale = Vec3::new(w, 1.0, wall_h);
            }
            ArenaWallSide::Front => {
                tf.translation = Vec3::new(0.0, wall_h * 0.5, d * 0.5);
                tf.scale = Vec3::new(w, 1.0, wall_h);
            }
            ArenaWallSide::Left => {
                tf.translation = Vec3::new(-w * 0.5, wall_h * 0.5, 0.0);
                tf.scale = Vec3::new(wall_h, 1.0, d);
            }
            ArenaWallSide::Right => {
                tf.translation = Vec3::new(w * 0.5, wall_h * 0.5, 0.0);
                tf.scale = Vec3::new(wall_h, 1.0, d);
            }
        }
    }

    if let Ok(mut sky_vis) = sky_q.single_mut() {
        *sky_vis = if custom.enclosure == ArenaEnclosurePreset::Enclosed {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
}

pub fn sync_sky_position(
    cam_q: Query<&Transform, (With<PlayerCamera>, Changed<Transform>)>,
    mut sky_q: Query<&mut Transform, (With<SkyBackdropCube>, Without<PlayerCamera>)>,
    mut last_pos: Local<Option<Vec3>>,
) {
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };
    if *last_pos == Some(cam_tf.translation) {
        return;
    }
    *last_pos = Some(cam_tf.translation);
    if let Ok(mut sky_tf) = sky_q.single_mut()
        && sky_tf.translation != cam_tf.translation
    {
        sky_tf.translation = cam_tf.translation;
    }
}

/// Live Alt-shortcuts during Training to cycle Theme, Pattern, Sky, or Enclosure instantaneously.
pub fn handle_training_arena_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut custom: ResMut<ArenaCustomization>,
) {
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if !alt {
        return;
    }
    for (idx, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(key) {
            custom.theme = ArenaThemePreset::ALL[idx];
        }
    }
    if keys.just_pressed(KeyCode::KeyP) {
        custom.pattern = custom.pattern.next();
    }
    if keys.just_pressed(KeyCode::KeyK) {
        custom.sky = custom.sky.next();
        if custom.enclosure == ArenaEnclosurePreset::Enclosed {
            custom.enclosure = ArenaEnclosurePreset::OpenCurb;
        }
    }
    if keys.just_pressed(KeyCode::KeyV) {
        custom.enclosure = custom.enclosure.next();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_spawn_zone_is_valid_and_inside_arena() {
        let config = ArenaConfig::default();
        let zone = config.default_spawn_zone();
        assert!(zone.min.x < zone.max.x);
        assert!(zone.min.y < zone.max.y);
        assert!(zone.min.z < zone.max.z);
        assert!(zone.contains(zone.center()));
    }

    fn srgb_u8_to_linear(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(rgb: [u8; 3]) -> f64 {
        0.2126 * srgb_u8_to_linear(rgb[0])
            + 0.7152 * srgb_u8_to_linear(rgb[1])
            + 0.0722 * srgb_u8_to_linear(rgb[2])
    }

    fn wcag_contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn srgb_distance(a: [u8; 3], b: [u8; 3]) -> f64 {
        let dr = f64::from(a[0]) - f64::from(b[0]);
        let dg = f64::from(a[1]) - f64::from(b[1]);
        let db = f64::from(a[2]) - f64::from(b[2]);
        (dr * dr + dg * dg + db * db).sqrt()
    }

    #[test]
    fn targets_and_high_contrast_reticle_stay_legible_across_all_arena_themes() {
        // Primary target (#D946EF) and secondary target (#06B6D4) used in `targets::spawning`.
        let primary_rgb = [217u8, 70u8, 239u8];
        let secondary_rgb = [6u8, 182u8, 212u8];
        // Pure white (#FFFFFF) over pure black (#000000) high-contrast reticle outline guarantees 21:1.
        assert!(wcag_contrast([255, 255, 255], [0, 0, 0]) >= 20.9);

        // Verify distinctness of primary vs secondary across blue-yellow/green-magenta axes (colorblind-safe).
        let green_delta = (i16::from(primary_rgb[1]) - i16::from(secondary_rgb[1])).abs();
        let red_delta = (i16::from(primary_rgb[0]) - i16::from(secondary_rgb[0])).abs();
        assert!(red_delta > 150 && green_delta > 100);

        // Verify AutoContrast and each preset maintain strong dark luminance & light chroma separation.
        for target_preset in TargetColorPreset::ALL {
            let (p_col, s_col) = target_preset.resolve_colors(ArenaThemePreset::Obsidian);
            let p_u8 = p_col.to_srgba().to_u8_array_no_alpha();
            let s_u8 = s_col.to_srgba().to_u8_array_no_alpha();
            assert!(
                srgb_distance(p_u8, s_u8) >= 120.0,
                "Target preset {:?} primary vs secondary too close",
                target_preset
            );
        }

        for theme in ArenaThemePreset::ALL {
            let palette = theme.palette();
            let (p_auto, s_auto) = TargetColorPreset::AutoContrast.resolve_colors(theme);
            let auto_p_rgb = p_auto.to_srgba().to_u8_array_no_alpha();
            let auto_s_rgb = s_auto.to_srgba().to_u8_array_no_alpha();
            let wall = palette.wall.to_srgba().to_u8_array_no_alpha();
            let floor = palette.floor.to_srgba().to_u8_array_no_alpha();
            let is_dark = relative_luminance(wall) < 0.15;
            for surface in [wall, floor] {
                let c_primary = wcag_contrast(auto_p_rgb, surface);
                let c_secondary = wcag_contrast(auto_s_rgb, surface);
                let dist_primary = srgb_distance(auto_p_rgb, surface);
                let dist_secondary = srgb_distance(auto_s_rgb, surface);
                if is_dark {
                    assert!(
                        c_primary >= 3.5 && c_secondary >= 4.0,
                        "Dark theme {:?} luminance contrast too low: primary={c_primary:.2}, secondary={c_secondary:.2}",
                        theme
                    );
                } else {
                    assert!(
                        dist_primary >= 120.0 && dist_secondary >= 120.0,
                        "Light theme {:?} chroma separation too low: dist=({dist_primary:.1},{dist_secondary:.1})",
                        theme
                    );
                }
            }
        }
    }
}
