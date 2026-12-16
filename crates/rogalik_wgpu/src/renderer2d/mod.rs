use rogalik_arena::Id;
use rogalik_math::vectors::Vector2f;

use crate::assets::{
    atlas::SpriteParams, bind_groups::BindGroupLayoutKind, camera::Camera2d,
    font::get_text_sprites, material::Material, WgpuAssets,
};
use crate::structs::BindParams;
use crate::{GraphicsError, ShaderUniform};

mod postprocess;
mod sprite_pass;
mod text;
pub(crate) mod uniforms;

pub struct Renderer2d {
    sprite_pass: sprite_pass::SpritePass,
    postprocess_renderer: postprocess::PostProcessRenderer,
    #[cfg(all(dev_tools, feature = "capture"))]
    pub(crate) recorder: crate::tools::Recorder,
    rendering_resolution: Option<(u32, u32)>, // for pixel perfect renders
    uniforms: uniforms::Uniforms,
    text_cache: text::TextCache,
}
impl Renderer2d {
    pub(crate) fn new() -> Self {
        let sprite_pass = sprite_pass::SpritePass::new(wgpu::Color::BLACK);
        Self {
            sprite_pass,
            postprocess_renderer: postprocess::PostProcessRenderer::default(),
            #[cfg(all(dev_tools, feature = "capture"))]
            recorder: crate::tools::Recorder::default(),
            rendering_resolution: None,
            uniforms: uniforms::Uniforms::default(),
            text_cache: Default::default(),
        }
    }
    pub(crate) fn set_clear_color(&mut self, color: wgpu::Color) {
        self.uniforms.globals.clear_color = [
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ];
        self.sprite_pass.clear_color = color;
    }
    pub(crate) fn init_user_uniform(&mut self, uniform: ShaderUniform) {
        if self.uniforms.user_data.is_some() {
            log::error!("User uniform type is already defined");
            return;
        }
        self.uniforms.user_data = Some(uniform);
    }
    pub(crate) fn update_user_uniform<T>(&mut self, data: T) -> Result<(), GraphicsError>
    where
        T: bytemuck::NoUninit,
    {
        self.uniforms
            .user_data
            .as_mut()
            .ok_or(GraphicsError::NotReady("User uniform is not defined"))?
            .update(data)
    }
    pub(crate) fn resize(&mut self, w: u32, h: u32) {
        self.uniforms.globals.viewport_size = [w as f32, h as f32];
        if self.rendering_resolution.is_none() {
            self.uniforms.globals.render_size = [w as f32, h as f32];
        }
    }
    pub(crate) fn set_rendering_resolution(&mut self, w: u32, h: u32) -> Result<(), GraphicsError> {
        self.rendering_resolution = Some((w, h));
        self.uniforms.globals.render_size = [w as f32, h as f32];
        Ok(())
    }
    pub(crate) fn create_downscale_wgpu_data(
        &mut self,
        assets: &WgpuAssets,
        device: &wgpu::Device,
        texture_format: &wgpu::TextureFormat,
    ) -> Result<(), GraphicsError> {
        if let Some((w, h)) = self.rendering_resolution {
            log::debug!("Creating upscale pass with w:{}, h:{}", w, h);
            self.postprocess_renderer.create_downscale_wgpu_data(
                assets,
                w,
                h,
                device,
                texture_format,
            )?;
        }
        Ok(())
    }
    pub(crate) fn create_wgpu_data(
        &mut self,
        assets: &WgpuAssets,
        width: u32,
        height: u32,
        device: &wgpu::Device,
        texture_format: &wgpu::TextureFormat,
    ) -> Result<(), GraphicsError> {
        log::debug!("Creating Renderer2d data with w:{}, h:{}", width, height);
        self.create_downscale_wgpu_data(assets, device, texture_format)?;
        self.postprocess_renderer.create_wgpu_data(
            assets
                .bind_group_layouts
                .get(&BindGroupLayoutKind::PostProcessInput)
                .ok_or(GraphicsError::InternalError)?,
            width,
            height,
            device,
            texture_format,
        )?;
        self.uniforms.create_wgpu_data(
            assets
                .bind_group_layouts
                .get(&BindGroupLayoutKind::Globals)
                .ok_or(GraphicsError::InternalError)?,
            device,
        );
        self.sprite_pass.create_wgpu_data();
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_atlas_sprite(
        &mut self,
        assets: &WgpuAssets,
        index: usize,
        material_name: &str,
        camera_id: Id<Camera2d>,
        position: Vector2f,
        z_index: i32,
        size: Vector2f,
        params: SpriteParams,
    ) -> Result<(), GraphicsError> {
        let (material_id, material) = get_material(material_name, assets)?;

        let bind_params = BindParams {
            camera_id,
            material_id,
            shader_id: material.shader_id,
        };

        if params.slice.is_some() {
            let s = material
                .atlas
                .as_ref()
                .ok_or_else(|| GraphicsError::MaterialError("atlas error".to_string()))?
                .get_sliced_sprite(index, position, size, params);
            self.sprite_pass
                .add_to_queue(&s.0, &s.1, z_index, bind_params);
        } else {
            let s = material
                .atlas
                .as_ref()
                .ok_or_else(|| GraphicsError::MaterialError("atlas error".to_string()))?
                .get_sprite(index, position, size, params);
            self.sprite_pass
                .add_to_queue(&s.0, &s.1, z_index, bind_params);
        };
        Ok(())
    }
    pub(crate) fn get_text_dimensions(
        &mut self,
        assets: &mut WgpuAssets,
        font: &str,
        text: &str,
        size: f32,
        max_width: Option<f32>,
    ) -> Option<Vector2f> {
        // TODO ask for optional font size for caching together with rendered
        // font?
        let layout = self
            .text_cache
            .get(assets, font, text, size, size, max_width)
            .ok()?;
        Some(Vector2f::new(layout.width, layout.height))
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_text(
        &mut self,
        assets: &mut WgpuAssets,
        font_name: &str,
        text: &str,
        camera_id: Id<Camera2d>,
        position: Vector2f,
        z_index: i32,
        render_size: f32,
        font_size: f32,
        max_width: Option<f32>,
        params: crate::assets::font::TextParams,
    ) -> Result<Vector2f, GraphicsError> {
        let layout =
            self.text_cache
                .get(assets, font_name, text, render_size, font_size, max_width)?;
        let sprites = get_text_sprites(assets, layout, position, params)?;

        let material = assets.get_material(&layout.material_id).ok_or_else(|| {
            GraphicsError::ResourceNotFound(format!("material: {:?}", layout.material_id))
        })?;

        let bind_params = BindParams {
            camera_id,
            material_id: layout.material_id,
            shader_id: material.shader_id,
        };

        for s in sprites {
            self.sprite_pass
                .add_to_queue(&s.0, &s.1, z_index, bind_params);
        }

        Ok(Vector2f::new(layout.width, layout.height))
    }
    pub(crate) fn draw_mesh(
        &mut self,
        assets: &WgpuAssets,
        material_name: &str,
        camera_id: Id<Camera2d>,
        vertices: &[crate::structs::Vertex],
        indices: &[u16],
        z_index: i32,
    ) -> Result<(), GraphicsError> {
        let (material_id, material) = get_material(material_name, assets)?;

        let bind_params = BindParams {
            camera_id,
            material_id,
            shader_id: material.shader_id,
        };
        self.sprite_pass
            .add_to_queue(vertices, indices, z_index, bind_params);

        Ok(())
    }

    pub(crate) fn render(
        &mut self,
        assets: &WgpuAssets,
        time: f32,
        surface: &wgpu::Surface,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), GraphicsError> {
        for camera in assets.cameras.values() {
            camera.write_buffer(queue)?;
        }

        self.uniforms.globals.time = time;
        self.uniforms.write_buffers(queue)?;

        let output = surface
            .get_current_texture()
            .map_err(|_| GraphicsError::NotReady("surface texture"))?;

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Renderer2D Encoder"),
        });

        let post_process_queue = self.postprocess_renderer.queue(assets);

        let target = if !post_process_queue.is_empty() {
            self.postprocess_renderer.view()?
        } else {
            &view
        };

        self.sprite_pass
            .render(
                assets,
                &mut encoder,
                device,
                queue,
                self.uniforms
                    .bind_group
                    .as_ref()
                    .ok_or(GraphicsError::NotReady("uniforms bind group"))?,
                target,
            )
            .inspect_err(|e| log::error!("sprite pass rendering failed: {e}"))?;

        if !post_process_queue.is_empty() {
            self.postprocess_renderer.render(
                assets,
                &mut encoder,
                &post_process_queue,
                &view,
                self.uniforms
                    .bind_group
                    .as_ref()
                    .ok_or(GraphicsError::NotReady("uniforms bind group"))?,
            )?
        };

        queue.submit(std::iter::once(encoder.finish()));

        #[cfg(all(dev_tools, feature = "capture"))]
        {
            self.recorder.handle_queue(
                self.uniforms.globals.viewport_size[0] as u32,
                self.uniforms.globals.viewport_size[1] as u32,
                device,
                queue,
                &output,
            );
        }

        output.present();

        self.text_cache.clean();

        Ok(())
    }
}

fn get_material<'a>(
    name: &str,
    assets: &'a WgpuAssets,
) -> Result<(Id<Material>, &'a Material), GraphicsError> {
    let material_id = assets
        .get_material_id(name)
        .ok_or_else(|| GraphicsError::ResourceNotFound(format!("material: {name}")))?;
    let material = assets
        .get_material(material_id)
        .ok_or_else(|| GraphicsError::ResourceNotFound(format!("material: {material_id:?}")))?;
    Ok((*material_id, material))
}
