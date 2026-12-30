use super::{AppScene, SceneResult, d2::Scene2D, d3::Scene3D, resources::{Fps, FrameTimings}};
use crate::{core::Resources, debug::DebugManager};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SceneKind
{
    #[default]
    D2,
    D3,
}

impl SceneKind
{
    fn index(self) -> usize
    {
        match self
        {
            Self::D2 => 0,
            Self::D3 => 1,
        }
    }
}

pub struct SceneSlot
{
    pub scene:     Box<dyn AppScene>,
    pub resources: Resources,
    initialized:   bool,
}

impl SceneSlot
{
    fn new(scene: impl AppScene + 'static) -> Self
    {
        let mut resources = Resources::new();
        resources.insert(Fps(0.0));
        resources.insert(FrameTimings::default());
        Self
        {
            scene: Box::new(scene),
            resources,
            initialized: false
        }
    }
}

pub struct SceneManager
{
    active: SceneKind,
    slots:  [SceneSlot; 2],
}

impl Default for SceneManager
{
    fn default() -> Self
    {
        Self
        {
            active: SceneKind::D2,
            slots:  [SceneSlot::new(Scene2D::default()), SceneSlot::new(Scene3D::default())],
        }
    }
}

impl SceneManager
{
    /// Initializes a scene only on its first selection. Switching back preserves its state.

    pub fn select(
        &mut self,
        context: &crate::backend::context::Context,
        requested: SceneKind,
        format: wgpu::TextureFormat,
        resolution: [u32; 2]
    ) -> SceneResult
    {
        let next = &mut self.slots[requested.index()];
        if !next.initialized
        {
            let initialize = || next.scene.initialize(context, &mut next.resources, format, resolution);
            #[cfg(feature = "profiling")]
            crate::profiling::with_session(context, initialize)?;
            #[cfg(not(feature = "profiling"))]
            {
                let mut initialize = initialize;
                initialize()?;
            }
            next.initialized = true;
        }
        if requested != self.active
        {
            let previous = self.active_mut();
            if previous.initialized
            {
                previous.scene.deactivate(&previous.resources);
            }
        }
        self.active = requested;
        let next = self.active_mut();
        next.scene.resize(&next.resources, resolution);
        Ok(())
    }

    pub fn active_mut(&mut self) -> &mut SceneSlot
    {
        &mut self.slots[self.active.index()]
    }

    pub fn resize(&mut self, resolution: [u32; 2])
    {
        for slot in &mut self.slots
        {
            if slot.initialized
            {
                slot.scene.resize(&slot.resources, resolution);
            }
        }
    }

    pub fn selector(&self, debug: &DebugManager) -> SceneKind
    {
        let mut selected = self.active;
        debug
            .create_widget("Scènes")
            .window()
            .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
            .size([240.0, 100.0])
            .show(|w|
            {
                w
                    .ui
                    .horizontal(|ui|
                    {
                        ui.radio_value(&mut selected, SceneKind::D2, "2D");
                        ui.radio_value(&mut selected, SceneKind::D3, "3D");
                    });
                w.ui.small("F1 : 2D · F2 : 3D");
            });
        selected
    }

    pub fn selected(&self) -> SceneKind
    {
        self.active
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Calls
    {
        initialize: usize,
        deactivate: usize,
        resolution: [u32; 2],
    }

    struct TestScene
    {
        calls: Rc<RefCell<Calls>>,
        fail:  bool,
    }

    impl AppScene for TestScene
    {
        fn initialize(
            &mut self,
            context: &crate::backend::context::Context,
            resources: &mut Resources,
            _format: wgpu::TextureFormat,
            _resolution: [u32; 2]
        ) -> SceneResult
        {
            self.calls.borrow_mut().initialize += 1;
            if self.fail
            {
                return Err(std::io::Error::other("initialization failed").into());
            }
            resources.insert(context.clone());
            resources.insert(0_usize);
            Ok(())
        }

        fn update(&mut self, resources: &Resources, _dt: f32, _resolution: [u32; 2])
        {
            *resources.write_resource::<usize>() += 1;
        }

        fn deactivate(&mut self, _resources: &Resources)
        {
            self.calls.borrow_mut().deactivate += 1;
        }

        fn resize(&mut self, _resources: &Resources, resolution: [u32; 2])
        {
            self.calls.borrow_mut().resolution = resolution;
        }
    }

    fn manager(fail_3d: bool) -> (SceneManager, [Rc<RefCell<Calls>>; 2])
    {
        let calls = [Rc::default(), Rc::default()];
        let scenes = SceneManager
        {
            active: SceneKind::D2,
            slots: [
                SceneSlot::new(TestScene
                {
                    calls: Rc::clone(&calls[0]),
                    fail:  false
                }),
                SceneSlot::new(TestScene
                {
                    calls: Rc::clone(&calls[1]),
                    fail:  fail_3d
                }),
            ],
        };
        (scenes, calls)
    }

    #[test]
    fn switching_preserves_isolated_state_and_initializes_each_scene_once()
    {
        let (device, queue)     = wgpu::Device::noop(&Default::default());
        let context             = crate::backend::context::from_raw(device, queue);
        let (mut scenes, calls) = manager(false);
        let format              = wgpu::TextureFormat::Rgba8UnormSrgb;
        scenes.select(&context, SceneKind::D2, format, [320, 180]).unwrap();
        let slot = scenes.active_mut();
        assert!(slot.resources.read_resource::<crate::backend::context::Context>().same_device(&context));
        slot.scene.update(&slot.resources, 0.1, [320, 180]);
        *slot.resources.write_resource::<usize>() = 42;

        scenes.select(&context, SceneKind::D3, format, [320, 180]).unwrap();
        assert_eq!(*scenes.active_mut().resources.read_resource::<usize>(), 0);
        let slot = scenes.active_mut();
        assert!(slot.resources.read_resource::<crate::backend::context::Context>().same_device(&context));
        slot.scene.update(&slot.resources, 0.1, [320, 180]);
        scenes.resize([640, 360]);
        scenes.select(&context, SceneKind::D2, format, [640, 360]).unwrap();

        assert_eq!(*scenes.active_mut().resources.read_resource::<usize>(), 42);
        scenes.select(&context, SceneKind::D3, format, [640, 360]).unwrap();
        assert_eq!(*scenes.active_mut().resources.read_resource::<usize>(), 1);
        for calls in &calls
        {
            assert_eq!(calls.borrow().initialize, 1);
            assert_eq!(calls.borrow().resolution, [640, 360]);
        }
        assert_eq!(calls[0].borrow().deactivate, 2);
        assert_eq!(calls[1].borrow().deactivate, 1);
    }

    #[test]
    fn failed_initialization_keeps_the_current_scene_active()
    {
        let (device, queue)     = wgpu::Device::noop(&Default::default());
        let context             = crate::backend::context::from_raw(device, queue);
        let (mut scenes, calls) = manager(true);
        let format              = wgpu::TextureFormat::Rgba8UnormSrgb;
        scenes.select(&context, SceneKind::D2, format, [320, 180]).unwrap();
        assert!(scenes.select(&context, SceneKind::D3, format, [320, 180]).is_err());
        assert_eq!(scenes.selected(), SceneKind::D2);
        assert_eq!(calls[0].borrow().deactivate, 0);
        assert!(!scenes.slots[1].initialized);
    }
}
