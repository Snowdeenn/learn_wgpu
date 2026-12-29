// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Surface de fenêtre, acquisition et clôture des frames.
//!
//! Créer un [`Renderer`] après la fenêtre. Lors d’un redraw, acquérir une frame,
//! encoder le contenu puis appeler `finish` une seule fois. En cas d’erreur,
//! abandonner la frame sans soumettre son contenu partiel. [`OffscreenFrame`]
//! fournit un cycle équivalent pour une vue sans surface de fenêtre.

use crate::api::scene::RenderData;
use crate::backend::{encoder::{CommandEncoder, submit}, pass::RenderPass};
use crate::backend::{pass::PassList, target::{WeakRenderTarget, self, RenderTarget}, RenderError, RenderResult};
use std::sync::Arc;

use winit::window::Window;

use super::context::{self, Context};

#[cfg(feature = "profiling")]
use crate::profiling::{FrameProfiling, ProfilingContext, begin_profiled_frame, end_profiled_frame};

#[derive(Debug)]
pub enum RendererInitError
{
    Surface(wgpu::CreateSurfaceError),
    Adapter(wgpu::RequestAdapterError),
    Context(context::InitError),
    Device(wgpu::RequestDeviceError),
    SurfaceConfiguration,
}
impl std::fmt::Display for RendererInitError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Surface(e)           => write!(f, "Surface creation failed: {e}"),
            Self::Adapter(e)           => write!(f, "Adapter request failed: {e}"),
            Self::Context(e)           => write!(f, "Context initialization failed: {e}"),
            Self::SurfaceConfiguration => f.write_str("No compatible surface configuration"),
            Self::Device(e)            => write!(f, "Device request failed: {e}"),
        }
    }
}
impl std::error::Error for RendererInitError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Surface(e) => Some(e),
            Self::Adapter(e) => Some(e),
            Self::Context(e) => Some(e),
            Self::Device(e)  => Some(e),
            _                => None,
        }
    }
}

/// Surface et configuration GPU d’une fenêtre.
///
/// L’application conserve la fenêtre et traite les événements de redimensionnement.
pub struct Renderer
{
    instance: wgpu::Instance,
    context:  Context,

    pub surface: wgpu::Surface<'static>,
    pub conf:    wgpu::SurfaceConfiguration,

    window_targets: Vec<WeakRenderTarget>,
}

pub fn select_surface_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat>
{
    formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .or_else(|| formats.first().copied())
}

impl Renderer
{
    /// Crée le renderer et sa connexion GPU indépendante.

    ///

    /// # Errors

    /// Retourne une erreur de surface, d’adaptateur, de contexte, de configuration

    /// ou de device. Le texte se crée séparément avec `text::TextSystem`.

    pub fn new(window: Arc<Window>, descriptor: &wgpu::DeviceDescriptor<'_>,) -> Result<Self, RendererInitError>
    {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor
            {
                backends:                 wgpu::Backends::all(),
                flags:                    wgpu::InstanceFlags::debugging() | wgpu::InstanceFlags::VALIDATION,
                memory_budget_thresholds: Default::default(),
                backend_options:          Default::default(),
                display:                  None,
            });

        // La surface possede un clone de l'Arc : sa duree de vie peut etre 'static.
        let surface = instance
            .create_surface(window.clone())
            .map_err(RendererInitError::Surface)?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions
                {
                    power_preference:       wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: false,
                    compatible_surface:     Some(&surface),
                    ..Default::default()
                }))
            .map_err(RendererInitError::Adapter)?;

        let size         = window.inner_size();
        let capabilities = surface.get_capabilities(&adapter);
        let format = select_surface_format(&capabilities.formats)
            .ok_or(RendererInitError::SurfaceConfiguration)?;

        let mut conf = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or(RendererInitError::SurfaceConfiguration)?;

        conf.present_mode = wgpu::PresentMode::Fifo;
        conf.format       = format;

        // Keep devices without native wireframe support usable.
        let descriptor = wgpu::DeviceDescriptor
        {
            required_features: descriptor.required_features
                | (adapter.features() & wgpu::Features::POLYGON_MODE_LINE),
            ..descriptor.clone()
        };
        let context = pollster::block_on(
            context::create(&adapter, &descriptor)
        )
            .map_err(RendererInitError::Device)?;

        surface.configure(context.device(), &conf);

        Ok(Self
            {
                instance,
                context,
                surface,
                conf,
                window_targets: Vec::new(),
            })
    }

    pub fn instance(&self) -> &wgpu::Instance
    {
        &self.instance
    }
    pub fn context(&self) -> &Context
    {
        &self.context
    }

    /// Reconfigure la surface et les cibles liées à la taille de fenêtre.

    ///

    /// Une taille nulle est ignorée. L’hôte actualise séparément ses caméras.

    pub fn resize(&mut self, size: winit::dpi::PhysicalSize<u32>,) -> RenderResult<()>
    {
        if size.width      == 0
            || size.height == 0
        {
            return Ok(());
        }

        self.conf.width  = size.width;
        self.conf.height = size.height;

        self
            .surface
            .configure(
            self.context.device(),
            &self.conf,
        );

        self.resize_window_targets(
            size.width,
            size.height,
        )?;

        Ok(())
    }

    pub fn track_window_target(&mut self, target: &RenderTarget,) -> RenderResult<()>
    {
        if !self.context.same_device(target.context())
        {
            return Err(RenderError::new(
                    "renderer",
                    "render target belongs to another device",
                ));
        }

        if !target.size_policy().is_window()
        {
            return Err(RenderError::new(
                    "renderer",
                    "render target does not use window sizing",
                ));
        }

        if self
            .window_targets
            .iter()
            .any(|tracked| tracked.same_target(target))
        {
            return Ok(());
        }

        target::resize(
            target,
            self.conf.width,
            self.conf.height,
        )?;

        self.window_targets.push(target.downgrade());

        Ok(())
    }

    fn resize_window_targets(&mut self, width: u32, height: u32,) -> RenderResult<()>
    {
        let mut targets = Vec::new();

        self
            .window_targets
            .retain(|weak|
            {
                match weak.upgrade()
                {
                    Some(target) =>
                    {
                        targets.push(target);
                        true
                    }

                    None => false,
                }
            });

        for target in targets
        {
            target::resize(&target, width, height)?;
        }

        Ok(())
    }

    /// Acquiert une image et commence l’encodage.

    ///

    /// `Ok(None)` signifie que cette image doit être sautée. Éviter cet appel pour

    /// une fenêtre de taille nulle. Terminer une frame réussie avec `finish`.

    ///

    /// # Errors

    /// Retourne une erreur lorsque l’acquisition ne peut pas être récupérée.

    pub fn begin_frame<'a>(&'a self, window: &'a Window) -> Result<Option<Frame<'a>>, &'a str>
    {
        let surface = &self.surface;
        let conf    = &self.conf;

        let frame = match surface.get_current_texture()
        {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) =>
            {
                // Libérer la texture acquise avant de reconfigurer la surface.
                drop(frame);
                surface.configure(self.context.device(), conf);
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Outdated =>
            {
                surface.configure(self.context.device(), conf);
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded =>
            {
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation =>
            {
                return Err("Surface perdue ou erreur de validation wgpu");
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor
            {
                label: Some("Frame view"),
                ..Default::default()
            });

        super::report::begin();

        let cleanup = FrameCleanup::new(&self.context);

        Ok(Some(Frame
                {
                    context: &self.context,
                    window,
                    texture_surface: frame,
                    view,
                    encoder: CommandEncoder::new_for_frame(
                        &self.context,
                        Some("Velum frame encoder"),
                        #[cfg(feature = "profiling")]
                        cleanup.profiling_context(),
                    ),
                    _cleanup: cleanup,
                }))
    }
}

/// Runs after the frame's encoder is discarded or submitted.
struct FrameCleanup
{
    report_id: Option<u64>,
    uploads:   Option<crate::profiling::UploadStatistics>,
    context:   Context,
    #[cfg(feature = "profiling")]
    profiling: Option<FrameProfiling>,
}
impl FrameCleanup
{
    fn new(context: &Context) -> Self
    {
        #[cfg(feature = "profiling")]
        let profiling = begin_profiled_frame(context)
            .unwrap_or_else(|error|
            {
                super::report::diagnostic("profiling", format!("Frame profiling could not start: {error:?}"));
                None
            });

        Self
        {
            report_id: Some(super::report::current_id()),
            uploads:   None,
            context:   context.clone(),
            #[cfg(feature = "profiling")]
            profiling,
        }
    }
    fn capture_uploads(&mut self) -> crate::profiling::UploadStatistics
    {
        *self.uploads.get_or_insert_with(|| super::report::collect_uploads(&self.context))
    }

    fn close(&mut self, outcome: super::report::FrameOutcome)
    {
        let Some(id) = self.report_id.take() else
        {
            return
        };
        let uploads = self.capture_uploads();
        super::report::publish(id, outcome, uploads);
        #[cfg(feature = "profiling")]
        if let Some(profiling) = self.profiling.take()
        {
            if let Err(error) = end_profiled_frame(&self.context, profiling, outcome, uploads)
            {
                super::report::diagnostic("profiling", format!("Frame profiling could not end: {error:?}"));
            }
        }
    }
    #[cfg(feature = "profiling")]
    pub(crate) fn profiling_context(&self,) -> Option<ProfilingContext>
    {
        self
            .profiling
            .as_ref()
            .map(FrameProfiling::context)
    }
}

impl Drop for FrameCleanup
{
    fn drop(&mut self)
    {
        self.close(super::report::FrameOutcome::Abandoned);
        super::text::reset_frame();
        //super::discard();
    }
}

/// Velum's same immediate-upload lifecycle for an application-owned output view.
/// Resources are recycled only after submission or after the encoder is dropped.
pub struct OffscreenFrame
{
    encoder:  CommandEncoder,
    view:     wgpu::TextureView,
    _cleanup: FrameCleanup,
    _thread:  std::marker::PhantomData<std::rc::Rc<()>>,
}
impl OffscreenFrame
{
    pub fn new(context: &Context, view: wgpu::TextureView,) -> Result<Self, super::RenderError>
    {
        super::report::begin();
        let cleanup = FrameCleanup::new(context);

        Ok(Self
            {
                encoder: CommandEncoder::new_for_frame(
                    context,
                    Some("Velum offscreen frame encoder"),
                    #[cfg(feature = "profiling")]
                    cleanup.profiling_context(),
                ),
                view,
                _cleanup: cleanup,
                _thread:  std::marker::PhantomData,
            })
    }
    pub fn render_parts(&mut self) -> (&mut CommandEncoder, &wgpu::TextureView)
    {
        (&mut self.encoder, &self.view)
    }
    pub fn execute(
        &mut self,
        renderer: &mut crate::SceneRenderer,
        data: &mut RenderData,
    ) -> Result<(), super::pass::PassError>
    {
        renderer.execute_into(&mut self.encoder, &self.view, data)
    }
    pub fn finish(mut self) -> super::report::FrameReport
    {
        #[cfg(any(feature = "profiling-cpu",feature="profiling-metrics"))]
        let _context = crate::profiling::enter_optional_context(self.profiling_context());
        submit(self.encoder.finish());
        super::text::submitted();
        self._cleanup.close(super::report::FrameOutcome::Submitted);
        super::report::snapshot()
    }
    #[cfg(feature = "profiling")]
    pub fn profiling_context(&self) -> Option<ProfilingContext>
    {
        self._cleanup.profiling_context()
    }
}

pub struct Frame<'a>
{
    context:         &'a Context,
    window:          &'a Window,
    texture_surface: wgpu::SurfaceTexture,

    pub(crate) view:    wgpu::TextureView,
    pub(crate) encoder: CommandEncoder,

    _cleanup: FrameCleanup,
}

impl<'a> Frame<'a>
{
    pub fn execute(&mut self, passes: &mut PassList, data: &mut RenderData,) -> Result<(), super::pass::PassError>
    {
        #[cfg(feature = "profiling")]
        let _profiling = crate::profiling::enter_encoder_context(&self.encoder);
        super::pass::execute(passes,&mut self.encoder, &self.view, data)
    }

    pub fn size_in_pixels(&self) -> [u32; 2]
    {
        let size = self.texture_surface.texture.size();
        [size.width, size.height]
    }

    /// Accesses the encoder and output view for custom rendering integrations.

    pub fn render_parts(&mut self) -> (&mut CommandEncoder, &wgpu::TextureView)
    {
        (&mut self.encoder, &self.view)
    }

    #[deprecated(note = "Utiliser Frame::execute à la place")]
    #[allow(unused)]
    pub fn render(&mut self, draw: impl FnOnce(&mut RenderPass<'_>)) {
        // let mut pass = RenderPassBuilder::new()
        //     .with_label("Test Pass")
        //     .with_color_attachment_descriptor(wgpu::RenderPassColorAttachment {
        //         view: &self.view,
        //         depth_slice: None,
        //         resolve_target: None,
        //         ops: wgpu::Operations {
        //             load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        //             store: wgpu::StoreOp::Store,
        //         },
        //     })
        //     .begin(self.encoder.encoder_mut());
        let mut pass = self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        }
                    }
                )
            ],
            ..Default::default()
        });
        draw(&mut pass);
    }

    /// Soumet les commandes et présente l’image une seule fois.

    ///

    /// Si `measure_gpu_wait` vaut `true`, attend aussi le GPU et retourne une durée

    /// d’attente CPU ; cette mesure ne remplace pas un profilage GPU par timestamps.

    /// Ne pas appeler cette méthode après un échec d’encodage.

    pub fn finish(mut self, measure_gpu_wait: bool,) -> Option<std::time::Duration>
    {
        #[cfg(any(feature = "profiling-cpu",feature="profiling-metrics"))]
        let _context = crate::profiling::enter_optional_context(self.profiling_context());

        let commands   = self.encoder.finish();
        let submission = submit(commands);
        self._cleanup.capture_uploads();

        let gpu_wait = measure_gpu_wait
            .then(||
            {
                let start = std::time::Instant::now();

                self
                    .context
                    .device()
                    .poll(wgpu::PollType::Wait
                    {
                        submission_index: Some(submission),
                        timeout: Some(
                            std::time::Duration::from_secs(10)
                        ),
                    })
                    .map(|_| start.elapsed())
            })
            .and_then(Result::ok);

        super::text::submitted();

        self.window.pre_present_notify();
        {
            let _scope = crate::profile_scope!("surface.present");
            self.context.queue().present(self.texture_surface);
        }

        self._cleanup.close(super::report::FrameOutcome::Submitted);
        gpu_wait
    }
    #[cfg(feature = "profiling")]
    pub fn profiling_context(&self) -> Option<ProfilingContext>
    {
        self._cleanup.profiling_context()
    }
}
#[cfg(test)]
mod tests
{
    use super::select_surface_format;
    use wgpu::TextureFormat::*;

    #[test]
    fn surface_format_prefers_an_advertised_srgb_format()
    {
        assert_eq!(
            select_surface_format(&[Rgba8Unorm, Rgba8UnormSrgb, Bgra8UnormSrgb]),
            Some(Rgba8UnormSrgb)
        );
    }

    #[test]
    fn surface_format_falls_back_to_the_first_advertised_format()
    {
        assert_eq!(
            select_surface_format(&[Rgba8Unorm, Bgra8Unorm]),
            Some(Rgba8Unorm)
        );
    }

    #[test]
    fn empty_surface_formats_have_no_configuration()
    {
        assert_eq!(select_surface_format(&[]), None);
    }
}
