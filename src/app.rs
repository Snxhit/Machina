use std::{sync::Arc, time::{Duration, Instant}};
use pixels::{Pixels, SurfaceTexture};
use winit::{application::ApplicationHandler, event::{MouseButton, WindowEvent}, event_loop::{self, ActiveEventLoop}, keyboard::{KeyCode, PhysicalKey::{self, Code}}, window::{self, Window}};

use crate::{sim::{element::ElementType, sim::{self, Simulation}}, ui::{UiHit, hit_test, is_over_ui, layout, menu_rect}};
use crate::ui::{UIState, render_ui};

const FRAME_DT: Duration = Duration::from_nanos(1_000_000_000 / 60);
const SIM_W: usize = 320;
const SIM_H: usize = 180;
const MIN_BRUSH: u32 = 1;
const MAX_BRUSH: u32 = 7;

pub struct App {
    window: Option<Arc<Window>>,
    sim: Option<Simulation>,
    pixels: Option<Pixels<'static>>,
    mouse_pos: (f32, f32),
    is_left_clicked: bool,
    current_tool: crate::sim::element::ElementType,
    brush_menu_open: bool,
    hover: UiHit,
    brush_size: u32,
    last_redraw: Instant,
    next_redraw: Instant,
}

impl App {
    pub fn new() -> Self {
        Self {
            window: None,
            sim: None,
            pixels: None,
            mouse_pos: (0.0, 0.0),
            is_left_clicked: false,
            current_tool: ElementType::Sand,
            brush_menu_open: false,
            hover: UiHit::None,
            brush_size: 1,
            last_redraw: Instant::now(),
            next_redraw: Instant::now(),
        }
    }

    fn buffer_pos(&self) -> Option<(usize, usize)> {
        self.pixels.as_ref()?.window_pos_to_pixel(self.mouse_pos).ok()
    }

    fn ui_hit(&self) -> UiHit {
        match self.buffer_pos() {
            Some((x, y)) => hit_test(&layout(SIM_W), x, y, self.brush_menu_open),
            None => UiHit::None,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let window_attrs = Window::default_attributes()
                .with_title("Machina Sim")
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));

            let window = Arc::new(event_loop.create_window(window_attrs).unwrap());
            self.window = Some(window.clone());

            let sim_width = 320;
            let sim_height = 180;
            self.sim = Some(Simulation::new(sim_width, sim_height));

            let physical_size = window.inner_size();
            let surface_texture = SurfaceTexture::new(physical_size.width, physical_size.height, window);

            println!("Initialising hardware graphics.");
            let pixels = Pixels::new(sim_width, sim_height, surface_texture)
                .expect("Failed to initialise GPU buffer.");

            self.pixels = Some(pixels);
            println!("Hardware initialised!");
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: winit::window::WindowId, event: winit::event::WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                println!("Close requested, exiting.");
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event: key_event, ..} => {
                if key_event.state.is_pressed() {
                    match key_event.physical_key {
                        Code(KeyCode::KeyP) => {
                            use crate::sim::element::ElementType;
                            self.current_tool = match self.current_tool {
                                ElementType::Sand => {
                                    ElementType::Water
                                },
                                ElementType::Water => {
                                    ElementType::Wall
                                },
                                ElementType::Wall => {
                                    ElementType::Fire
                                },
                                ElementType::Fire => {
                                    ElementType::Sand
                                },
                                _ => {
                                    ElementType::Empty
                                },
                            };
                        },

                        Code(KeyCode::Space) => {
                            if let Some(x) = self.sim.as_mut() {
                                x.paused = !x.paused;
                            };
                        },

                        Code(KeyCode::BracketLeft) => {
                            self.brush_size = self.brush_size.saturating_sub(2).max(MIN_BRUSH);
                        }
                        Code(KeyCode::BracketRight) => {
                            self.brush_size = (self.brush_size + 2).min(MAX_BRUSH);
                        }

                        _ => {},
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button != MouseButton::Left {
                    return;
                }
                if !state.is_pressed() {
                    self.is_left_clicked = false;
                    return;
                }

                let hit = self.ui_hit();
                let mut paint = false;

                match hit {
                    UiHit::ToolButton => {
                        self.brush_menu_open = !self.brush_menu_open;
                    }

                    UiHit::Brush(b) => {
                        self.current_tool = b;
                        self.brush_menu_open = false;
                    }

                    UiHit::SizeDown => {
                        self.brush_size = self.brush_size.saturating_sub(2).max(MIN_BRUSH);
                    }

                    UiHit::SizeUp => {
                        self.brush_size = (self.brush_size + 2).min(MAX_BRUSH);
                    }

                    UiHit::PausePlay => {
                        if let Some(sim) = self.sim.as_mut() {
                            sim.paused = !sim.paused;
                        }
                        self.brush_menu_open = false;
                    }

                    UiHit::None => {
                        if self.brush_menu_open {
                            self.brush_menu_open = false;
                        } else {
                            paint = self.buffer_pos().map(|(_, y)| !is_over_ui(y, SIM_H)).unwrap_or(false);
                        }
                    }
                }

                self.is_left_clicked = paint;
                self.hover = self.ui_hit();
            }
            WindowEvent::CursorMoved { position , ..} => {
                self.mouse_pos = (position.x as f32, position.y as f32);
                self.hover = self.ui_hit()
            }
            WindowEvent::Resized(physical_size) => {
                if let Some(pixels) = &mut self.pixels {
                    let _ = pixels.resize_surface(physical_size.width, physical_size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let frame_dt = now.duration_since(self.last_redraw).as_secs_f32();
                self.last_redraw = now;              

                let paint_pos = self.buffer_pos();               

                if let (Some(window), Some(sim), Some(pixels)) = (&self.window, &mut self.sim, &mut self.pixels) {

                    let l = layout(SIM_W);

                    if self.is_left_clicked {
                        if let Some((x, y)) = paint_pos {
                            if !is_over_ui(y, SIM_H) && (!self.brush_menu_open || !menu_rect(&l).contains(x, y)) {
                                sim.spawn_brush(x as u32, y as u32, self.brush_size, self.current_tool);
                            }
                        }
                    }

                    sim.advance(frame_dt);

                    let frame = pixels.frame_mut();
                    frame.copy_from_slice(&sim.raw_output_buffer);

                    let state = UIState {
                        brush_color: [100, 100, 100, 255],
                        is_paused: sim.paused,
                        debug: sim.debug,
                        brush_menu_open: self.brush_menu_open,
                        selected_brush: self.current_tool,
                        hover: self.hover,
                        brush_size: self.brush_size,
                    };

                    render_ui(frame, sim.grid.width as usize, sim.grid.height as usize, &state);

                    window.pre_present_notify();
                    if let Err(err) = pixels.render() {
                        println!("Graphics rendering error: {:?}", err);
                        event_loop.exit();
                        return;
                    }
                }
            }
            _ => {}, 
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_redraw {
            self.next_redraw = now + FRAME_DT;
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        event_loop.set_control_flow(event_loop::ControlFlow::WaitUntil(self.next_redraw));
    }

}