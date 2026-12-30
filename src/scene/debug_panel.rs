use super::d2::resources::{
    CircleGeometry, ParticleControls, RectGeometry, ScenePipeline, SceneRendering, TriangleGeometry,
};
use super::resources::{Fps, FrameTimings};
use crate::api::Velum;
use crate::api::scene::Scene;
use crate::core::Resources;
use crate::debug::DebugManager;
use crate::effects::blur::BlurEffect;

pub(crate) fn metrics_panel(dm: &DebugManager, rs: &Resources)
{
    dm
        .create_widget("Métriques")
        .window()
        .anchor(egui::Align2::LEFT_BOTTOM, [10.0, -10.0])
        .size([460.0, 540.0])
        .show(|w|
        {
            let fps         = rs.read_resource::<Fps>();
            let mut timings = rs.write_resource::<FrameTimings>();
            w.metric("FPS lissés", &fps);
            w.ui.separator();
            w.metric(
                "Acquisition de l'image (lissée)",
                format!("{:.3} ms", timings.surface_acquire.average_ms),
            );
            #[cfg(feature = "profiling-cpu")]
            cpu_metrics(w.ui, &timings);
            #[cfg(not(feature = "profiling-cpu"))]
            w.ui.small("Les scopes CPU sont disponibles avec la feature profiling-cpu.");
            #[cfg(feature = "profiling-gpu")]
            if let Some(profile) = &timings.profile
            {
                let gpu = &profile.gpu;
                w
                    .ui
                    .label(format!(
                "GPU · {:?} · {:?} · {} pertes · {} abandons",
                profile.frame, gpu.status, gpu.lost, gpu.abandoned
            ));
                if gpu.status == crate::profiling::gpu::GpuFrameStatus::Unsupported
                {
                    w.ui.small("Timestamps indisponibles sur ce device.");
                }
                for (index, encoder) in gpu.encoders.iter().enumerate()
                {
                    egui::CollapsingHeader::new(format!("{:?} · {:?}", encoder.encoder, encoder.submission))
                        .id_salt(("gpu", index))
                        .default_open(true)
                        .show(w.ui, |ui|
                        {
                            for scope in &encoder.scopes
                            {
                                let time = scope
                                    .duration
                                    .map_or_else(
                                    || "invalide".to_string(),
                                    |d| format!("{:.3} ms", d.as_secs_f64() * 1000.),
                                );
                                ui.label(format!("{:?} · {} · {}", scope.kind, scope.name, time));
                            }
                        });
                }
            }
            else
            {
                w.ui.small("Profil GPU en attente.");
            }
            #[cfg(not(feature = "profiling-gpu"))]
            w.ui.small("Profil GPU désactivé à la compilation.");
            w.ui.checkbox(&mut timings.measure_gpu_wait, "Mesurer l'attente de fin GPU");
            if timings.measure_gpu_wait
            {
                w.metric(
                    "Attente CPU de fin GPU",
                    format!("{:.3} ms", timings.gpu_wait.average_ms),
                );
            }
            w
                .ui
                .small(
                "Cette mesure synchronise CPU/GPU et peut réduire les FPS. Ce n'est pas la durée GPU par timestamps.",
            );
            w.ui.separator();
            #[cfg(feature="profiling-metrics")]
            {
                use crate::profiling::metrics::builtin;
                if let Some(b)=builtin::catalog()
                {
                    let display = |v: Option<u64>| v.map_or_else(|| "indisponible".to_string(), |v| v.to_string());
                    if let Some(frame) = timings.profile.as_ref().and_then(|p| p.metrics.as_ref())
                    {
                        w.ui.small(format!("Frame collectée {:?}", frame.view()));
                        w.metric("Draw calls", display(frame.exact_counter(b.draw_calls).map(|v| v.value())));
                        w.metric("Batches", display(frame.exact_counter(b.batches).map(|v| v.value())));
                        w.metric("Instances dessinées", display(frame
                            .exact_counter(b.drawn_instances)
                            .map(|v| v.value())));
                    }
                    else
                    {
                        w.ui.small("Frame indisponible.");
                    }
                    if let Some(period) = &timings.period
                    {
                        w.metric("Instances envoyées / période", display(period
                            .exact_counter(b.uploaded_instances)
                            .map(|v| v.value())));
                        let size = period
                            .exact_counter(b.instance_bytes)
                            .map_or_else(
                            || "indisponible".to_string(),
                            |v| format!("{:.3} Mio", v.value() as f64 / 1048576.),
                        );
                        w.metric("Uploads instances / période", size);
                        w.metric("Allocations instances / période", display(period
                            .exact_counter(b.instance_allocations)
                            .map(|v| v.value())));
                    }
                    else
                    {
                        w.ui.small("Période de collecte indisponible.");
                    }
                }
                else
                {
                    w.ui.small("Métriques indisponibles.");
                }
            }
            #[cfg(not(feature="profiling-metrics"))]
            {
                const MIB: f64 = 1024.0 * 1024.0;
                let statistics = timings.statistics;
                w.metric("Instances envoyées / frame", statistics.uploads.uploaded_instances);
                w.metric("Instances dessinées / frame", statistics.render.drawn_instances);
                w.metric(
                    "Uploads instances / frame",
                    format!("{:.3} Mio", statistics.uploads.instance_bytes as f64 / MIB),
                );
                w.metric(
                    "Allocations d’instances / frame",
                    statistics.uploads.instance_allocations,
                );
                w.metric("Batches avant découpage / frame", statistics.render.batches);
                w.metric("Draw calls / frame", statistics.render.draw_calls);
                w.ui.small("Compteurs de la frame précédente. Draw calls : géométrie et effets, hors texte et egui.");
            }
        });
}

#[cfg(feature = "profiling-cpu")]
fn cpu_metrics(ui: &mut egui::Ui, timings: &FrameTimings)
{
    use crate::profiling::{CollectionStatus, scope_descriptor};
    use std::{collections::HashMap, time::Duration};

    if let Some(duration) = timings.particle_update
    {
        ui.label(format!(
            "Simulation particules (hors frame) · {:.3} ms",
            duration.as_secs_f64() * 1000.0
        ));
    }

    let Some(profile) = &timings.profile else
    {
        ui.small("Profil CPU en attente.");
        return;
    };

    const SCOPES: [(&str, &str); 10] = [
        ("particles.prepare", "Préparation particules"),
        ("text.prepare", "Préparation texte"),
        ("renderer.execute", "Préparation des effets et encodage"),
        ("pass.execute", "Exécution des passes"),
        ("pass.render", "Passes de rendu"),
        ("pass.compute", "Passes de calcul"),
        ("debug.flush_into", "Interface de debug"),
        ("encoder.finish", "Finalisation de l’encodeur"),
        ("queue.submit", "Soumission"),
        ("surface.present", "Présentation"),
    ];
    let mut totals: [Option<Duration>; SCOPES.len()] = [None; SCOPES.len()];
    let mut indices = HashMap::new();
    for scope in profile.cpu.threads.iter().flat_map(|thread| &thread.scopes)
    {
        let index = indices
            .entry(scope.scope)
            .or_insert_with(||
            {
                scope_descriptor(scope.scope)
                    .and_then(|descriptor| SCOPES.iter().position(|(name, _)| *name == descriptor.name))
            });
        if let Some(index) = *index
        {
            let total = &mut totals[index];
            *total = Some(total.unwrap_or_default().saturating_add(scope.inclusive));
        }
    }

    egui::CollapsingHeader::new("Scopes CPU · dernière frame")
        .default_open(true)
        .show(ui, |ui|
        {
            ui.small(format!("CPU · {:?} · {:?}", profile.frame, profile.cpu.status));
            ui.small("Durées inclusives cumulées par scope. L’exécution des passes comprend le rendu et le calcul.");
            for ((_, label), total) in SCOPES.into_iter().zip(totals)
            {
                if let Some(duration) = total
                {
                    ui.label(format!("{label} · {:.3} ms", duration.as_secs_f64() * 1000.0));
                }
            }
            if profile.cpu.status == CollectionStatus::Partial
            {
                let missing_parents: usize = profile.cpu.threads.iter().map(|thread| thread.missing_parents).sum();
                ui.small(format!(
                    "Profil partiel · {} événements perdus · {missing_parents} parents manquants",
                    profile.cpu.dropped_events
                ));
            }
        });
}

pub fn run(dm: &DebugManager, rs: &Resources)
{
    dm
        .create_widget("Contrôles")
        .window()
        .anchor(egui::Align2::RIGHT_TOP, [-10.0, 10.0])
        .size([380.0, 560.0])
        .show(|w|
        {
            w
                .create_widget("Rendu de la scène")
                .header(true)
                .show(|w|
                {
                    let mut selected = *rs.read_resource::<ScenePipeline>();
                    w
                        .ui
                        .horizontal(|ui|
                        {
                            ui.radio_value(&mut selected, ScenePipeline::Mesh, "Formes");
                            ui.radio_value(&mut selected, ScenePipeline::Texture, "Textures");
                        });
                    *rs.write_resource::<ScenePipeline>() = selected;

                    if selected == ScenePipeline::Mesh
                    {
                        w.ui.label("Forme des objets");
                        let mut chosen = None;
                        w
                            .ui
                            .horizontal(|ui|
                            {
                                if ui.button("Triangle").clicked()
                                {
                                    chosen = Some((**rs.read_resource::<TriangleGeometry>()).clone());
                                }
                                if ui.button("Rectangle").clicked()
                                {
                                    chosen = Some((**rs.read_resource::<RectGeometry>()).clone());
                                }
                                if ui.button("Cercle").clicked()
                                {
                                    chosen = Some((**rs.read_resource::<CircleGeometry>()).clone());
                                }
                            });
                        if let Some(mesh) = chosen
                        {
                            let mut velum          = rs.write_resource::<Velum>();
                            let rend               = rs.read_resource::<SceneRendering>();
                            let Scene { data, .. } = &mut *velum.scene_mut(rend.scene).unwrap();
                            let instances          = data.get_mut(rend.instances).unwrap();

                            for instance in instances.iter_mut()
                            {
                                instance.geometry = mesh.clone();
                            }
                        }
                    }
                });

            w
                .create_widget("Effets de particules")
                .header(true)
                .show(|w|
                {
                    let controls = rs.read_resource::<ParticleControls>();
                    let paused   = !crate::particle::effect_state(&controls.effect).active;
                    w.metric("État", if paused
                        {
                            "En pause"
                        }
                        else
                        {
                            "En cours"
                        });
                    let label = if paused
                    {
                        "Reprendre"
                    }
                    else
                    {
                        "Mettre en pause"
                    };
                    if w.button(label).clicked()
                    {
                        if paused
                        {
                            crate::particle::resume_effect(&controls.effect);
                        }
                        else
                        {
                            crate::particle::pause_effect(&controls.effect);
                        }
                    }
                });

            w
                .create_widget("Flou des particules")
                .header(true)
                .show(|w|
                {
                    let rendering = rs.read_resource::<SceneRendering>();
                    let mut velum = rs.write_resource::<Velum>();
                    let scene     = velum.scene_mut(rendering.scene).unwrap();
                    let blur      = scene.renderer.effect_mut::<BlurEffect>(rendering.blur).unwrap();
                    let settings  = &mut blur.settings;

                    w.ui.add(egui::Slider::new(&mut settings.spacing, 0.0..=4.0).text("Espacement (pixels)"));

                    w
                        .ui
                        .add(
                        egui::Slider::new(&mut settings.radius, 0..=crate::effects::blur::MAX_BLUR_RADIUS as u32)
                            .text("Rayon (voisins par côté)"),
                    );

                    w
                        .ui
                        .label(format!(
                "{} échantillons par pixel et par passe",
                2 * settings.radius + 1
            ));

                    w.ui.checkbox(&mut settings.manual, "Poids manuels");

                    w
                        .ui
                        .add_enabled_ui(!settings.manual, |ui|
                        {
                            ui.add(
                                egui::Slider::new(&mut settings.sigma, 0.05..=16.0)
                                    .logarithmic(true)
                                    .text("Sigma (étalement gaussien)"),
                            );
                        });

                    w.ui.checkbox(&mut settings.normalize, "Normaliser les poids");

                    if !settings.normalize
                    {
                        w.ui.small("Sans normalisation, la luminosité et l'opacité changent aussi.");
                    }

                    w
                        .ui
                        .small("Rayon ou espacement à 0 : aucun étalement. Chaque poids voisin est appliqué des deux côtés.");

                    if settings.manual
                        && w.button("Charger les poids gaussiens depuis sigma").clicked()
                    {
                        settings.generate_gaussian();
                    }

                    w
                        .ui
                        .collapsing("Poids du noyau", |ui|
                        {
                            let effective = settings.params([1.0, 0.0]);
                            for distance in 0..=settings.radius as usize
                            {
                                ui.horizontal(|ui|
                                    {
                                        ui.label(if distance == 0
                                            {
                                                "Centre".to_owned()
                                            }
                                            else
                                            {
                                                format!("±{distance}")
                                            });
                                        if settings.manual
                                        {
                                            ui.add(
                                                egui::DragValue::new(&mut settings.weights[distance])
                                                    .speed(0.005)
                                                    .range(0.0..=10.0),
                                            );
                                        }
                                        ui.label(format!("Poids appliqué : {:.5}", effective.weights[distance][0]));
                                    });
                            }
                        });

                    if w.button("Réinitialiser le flou").clicked()
                    {
                        *settings = Default::default();
                    }
                });

            w
                .create_widget("Objets de la scène")
                .header(true)
                .show(|w|
                {
                    let mut velum          = rs.write_resource::<Velum>();
                    let rend               = rs.read_resource::<SceneRendering>();
                    let Scene { data, .. } = &mut *velum.scene_mut(rend.scene).unwrap();
                    let instances          = data.get_mut(rend.instances).unwrap();

                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(w.ui, |ui|
                        {
                            for (index, instance) in instances.iter_mut().enumerate()
                            {
                                ui.push_id(index, |ui|
                                    {
                                        ui.collapsing(format!("Instance {index}"), |ui|
                                            {
                                                ui.label("Position");
                                                ui.add(egui::Slider::new(&mut instance.transform.translation.x, -300.0..=300.0)
                                                    .text("X"));
                                                ui.add(egui::Slider::new(&mut instance.transform.translation.y, -300.0..=300.0)
                                                    .text("Y"));
                                                ui.label("Taille");
                                                ui.add(egui::Slider::new(&mut instance.transform.scale.x, 0.0..=200.0)
                                                    .text("Largeur"));
                                                ui.add(egui::Slider::new(&mut instance.transform.scale.y, 0.0..=200.0)
                                                    .text("Hauteur"));
                                                ui.label("Rotation");
                                                ui.drag_angle(&mut instance.transform.rotation);
                                            });
                                    });
                            }
                        });
                });
        });
}
