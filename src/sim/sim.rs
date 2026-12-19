use std::time::{Duration, Instant};

use super::element::{Cell, ElementType};
use super::grid::WorldGrid;

pub const FIXED_DT: f32 = 1.0 / 60.0;
const MAX_STEPS_PER_FRAME: u32 = 5;
const HEAT_ABS_INDEX: [f32; 7] = [0.0, 0.3, 0.9, 0.0, 0.5, 0.0, 0.3];
const FIRE_RADIATE: f32 = 4.0;

#[derive(Clone, Copy)]
pub struct HeatConfig {
    pub ambient_temp: f32,
    pub max_temp: f32,
    pub fire_spawn_temp: f32,
    pub fire_min_temp: f32,
    pub fire_cool_rate: f32,
    pub fire_radiation: f32,
    pub ignition_temp: f32,
    pub water_evap_temp: f32,
    pub steam_temp: f32,
    pub steam_condense_temp: f32,
    pub cooling_factor: f32,
}

impl Default for HeatConfig {
    fn default() -> Self {
        Self {
            ambient_temp: 25.0,
            max_temp: 1000.0,
            fire_spawn_temp: 900.0,
            fire_min_temp: 40.0,
            fire_cool_rate: 6.0,
            fire_radiation: 24.0,
            ignition_temp: 100.0,
            water_evap_temp: 100.0,
            steam_temp: 110.0,
            steam_condense_temp: 95.0,
            cooling_factor: 0.96,
        }
    }
}

impl HeatConfig {
    #[inline(always)]
    pub fn absorption(&self, element: ElementType) -> f32 {
        match element {
            ElementType::Empty => 0.15,
            ElementType::Sand => 0.05,
            ElementType::Water => 0.9,
            ElementType::Steam => 0.1,
            ElementType::Wall => 0.25,
            ElementType::Fire => 0.5,
            ElementType::Oil => 0.8,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Debug {
    pub start_time: Instant,
    pub last_frame: Instant,
    pub frame_num: u64,
    pub elapsed_secs: f32,
    pub fps: f32,
}

pub struct Simulation {
    pub grid: WorldGrid,
    pub raw_output_buffer: Vec<u8>,
    pub rng_state: u64,
    pub paused: bool,
    pub debug: Debug,
    pub heat: HeatConfig,
    accumulator: f32,
}

impl Simulation {
    pub fn new(width: u32, height: u32) -> Self {
        let grid = WorldGrid::new(width, height);

        let raw_output_buffer = vec![0; (width * height * 4) as usize];

        let mut debug = Debug { start_time: Instant::now(), last_frame: Instant::now(), frame_num: 0, elapsed_secs: 0.0, fps: 0.0 };
        let mut sim = Self { grid, raw_output_buffer, rng_state: 0x9E3779B97F4A7C15, paused: false, debug, heat: HeatConfig::default(), accumulator: 0.0 };
        sim.gen_demo();
        sim
    }

    fn gen_demo(&mut self) {
        for x in 0..self.grid.width {
            for y in 0..self.grid.height {
                let idx = self.grid.get_index(x, y);
                if y > self.grid.height - 20 || (x > 80 && x < 220 && y > 80 && y < 100) {
                    self.grid.current_frame[idx] = Cell {
                        element_type: ElementType::Sand,
                        color: ElementType::Sand.color(),
                        vel_y: 0.0,
                        temp: self.heat.ambient_temp,
                    };
                }
            }
        }
        self.update_raw_buffer();
        self.grid.next_frame.copy_from_slice(&self.grid.current_frame);
    }

    pub fn update_raw_buffer(&mut self) {
        for (i, cell) in self.grid.current_frame.iter().enumerate() {
            let buffer_idx = i * 4;
            self.raw_output_buffer[buffer_idx..buffer_idx + 4].copy_from_slice(&cell.color);
        }
    }

    pub fn spawn_pixel(&mut self, x: u32, y: u32, element: ElementType) {
        if x < self.grid.width && y < self.grid.height {
            let idx = self.grid.get_index(x, y);

            if element == ElementType::Empty || self.grid.current_frame[idx].element_type == ElementType::Empty {
                let color = element.color();

                let temp = match element {
                    ElementType::Fire => self.heat.fire_spawn_temp,
                    ElementType::Steam => self.heat.steam_temp,
                    _ => self.heat.ambient_temp,
                };

                let cell = Cell {
                    element_type: element,
                    color,
                    vel_y: 0.0,
                    temp,
                };

                self.grid.current_frame[idx] = cell;
                self.grid.next_frame[idx] = cell;
            }
        }
    }

    pub fn spawn_brush(&mut self, cx: u32, cy: u32, size: u32, element: ElementType) {
        let radius = (size / 2) as i32;

        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let x = cx as i32 + dx;
                let y = cy as i32 + dy;

                if x < 0 || y < 0 || x >= self.grid.width as i32 || y >= self.grid.height as i32 {
                    continue;
                }

                self.spawn_pixel(x as u32, y as u32, element);
            }
        }
    }

    fn adv_debug(&mut self, output: bool) {
        let now = Instant::now();
        let dt = now.duration_since(self.debug.last_frame).as_secs_f32();
        self.debug.last_frame = now;

        self.debug.frame_num += 1;
        self.debug.elapsed_secs = self.debug.start_time.elapsed().as_secs_f32();

        if dt > 0.0 && dt < 0.25 {
            let instant = 1.0 / dt;
            self.debug.fps = if self.debug.fps == 0.0 {
                instant
            } else {
                self.debug.fps * 0.9 + instant * 0.1
            }
        }
    }

    pub fn advance(&mut self, frame_dt: f32) {
        self.adv_debug(false);

        if self.paused {
            self.accumulator = 0.0;
            return;
        }

        self.accumulator += frame_dt.min(0.25);

        let mut steps = 0;
        while self.accumulator >= FIXED_DT && steps < MAX_STEPS_PER_FRAME {
            self.tick();
            self.accumulator -= FIXED_DT;
            steps += 1;
        }

        if steps == MAX_STEPS_PER_FRAME {
            self.accumulator = self.accumulator.min(FIXED_DT);
        }

        self.update_raw_buffer();
    }

    pub fn tick(&mut self) {
        let width = self.grid.width;
        let height = self.grid.height;

        for cell in self.grid.next_frame.iter_mut() {
            *cell = Cell::empty();
        }
        self.grid.heat.fill(0.0);

        for y in (0..height).rev() {
            let left_to_right = y % 2 == 0;
            for i in 0..width {
                let x = if left_to_right { i } else { width - 1 - i };
                let current_idx = self.grid.get_index(x, y);
                let cell = self.grid.current_frame[current_idx];

                // maybe extrapolate all element behaviours
                // into seperate components?
                // cleaner that way
                match cell.element_type {
                    ElementType::Sand => {
                        if y + 1 < height {
                            let down_idx = self.grid.get_index(x, y + 1);
                            let below = self.grid.next_frame[down_idx];

                            if below.element_type == ElementType::Empty {
                                self.grid.next_frame[current_idx] = Cell::empty();
                                self.grid.next_frame[down_idx] = cell;
                                continue;
                            } else if below.element_type == ElementType::Water
                                && self.grid.current_frame[down_idx].element_type == ElementType::Water {
                                self.grid.next_frame[current_idx] = below;
                                self.grid.next_frame[down_idx] = cell;
                                continue;
                            } else {
                                let mut moved = false;

                                self.rng_state ^= self.rng_state << 13;
                                self.rng_state ^= self.rng_state >> 7;
                                self.rng_state ^= self.rng_state << 17;

                                let diagonals = if self.rng_state & 1 == 0 { [x.checked_sub(1), Some(x + 1)] } else { [Some(x + 1), x.checked_sub(1)] };

                                for target_x in diagonals {
                                    if let Some(nx) = target_x {
                                        if nx < width {
                                            let diag_idx = self.grid.get_index(nx, y + 1);
                                            let down_idx = self.grid.get_index(nx, y);
                                            if self.grid.next_frame[diag_idx].element_type == ElementType::Empty && self.grid.current_frame[down_idx].element_type == ElementType::Empty && self.grid.next_frame[down_idx].element_type == ElementType::Empty {
                                                self.grid.next_frame[current_idx] = Cell::empty();
                                                self.grid.next_frame[diag_idx] = cell;
                                                moved = true;
                                                break;
                                            } else if self.grid.next_frame[diag_idx].element_type == ElementType::Water && self.grid.current_frame[diag_idx].element_type == ElementType::Water && self.grid.current_frame[down_idx].element_type == ElementType::Empty && self.grid.next_frame[down_idx].element_type == ElementType::Empty {
                                                self.grid.next_frame[current_idx] = self.grid.current_frame[diag_idx];
                                                self.grid.next_frame[diag_idx] = cell;
                                                moved = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if !moved {
                                    self.grid.next_frame[current_idx] = cell;
                                }
                            }
                        } else {
                            self.grid.next_frame[current_idx] = cell;
                        }
                    },

                    ElementType::Water => {
                        if self.grid.current_frame[current_idx].temp > 100.0 {
                            self.grid.next_frame[current_idx] = Cell { element_type: ElementType::Steam, color: [232, 239, 239, 255], vel_y: 0.0, temp: 100.0 };
                            continue;
                        }

                        let mut moved = false;

                        if y + 1 < height {
                            let down_idx = self.grid.get_index(x, y + 1);
                            if self.grid.next_frame[down_idx].element_type == ElementType::Empty {
                                self.grid.next_frame[down_idx] = cell;
                                moved = true;
                            }
                        }

                        if !moved && y + 1 < height {
                            let left_first = ((x + y) % 2 == 0);
                            let diagonals = if left_first { [x.checked_sub(1), Some(x + 1)] } else { [Some(x + 1), x.checked_sub(1)] };

                            for target_x in diagonals {
                                if let Some(nx) = target_x {
                                    if nx < width {
                                        let diag_idx = self.grid.get_index(nx, y + 1);
                                        let down_idx = self.grid.get_index(nx, y);
                                        if self.grid.current_frame[diag_idx].element_type == ElementType::Empty && self.grid.current_frame[down_idx].element_type == ElementType::Empty
                                            && self.grid.next_frame[diag_idx].element_type == ElementType::Empty && self.grid.next_frame[down_idx].element_type == ElementType::Empty {
                                            self.grid.next_frame[diag_idx] = cell;
                                            moved = true;
                                            break;
                                        }
                                    }
                                }
                            }
                        }

                        let down_idx = self.grid.get_index(x, y + 1);
                        let supported = y + 1 >= height
                            || self.grid.next_frame[down_idx].element_type != ElementType::Empty;

                        if !moved && supported {
                            let left_first = ((x + y) % 2 == 0);
                            let directions = if left_first { [-1, 1] } else { [1, -1] };

                            let disp_rate = 5;

                            for dx in directions {
                                for i in 1..=disp_rate {
                                    let target_x = (x as i32) + (dx * i);

                                    if target_x < 0 || target_x >= (width as i32) {
                                        break;
                                    }

                                    let nx = target_x as u32;
                                    let check_idx = self.grid.get_index(nx, y);

                                    if self.grid.current_frame[check_idx].element_type != ElementType::Empty {
                                        break;
                                    }

                                    if self.grid.next_frame[check_idx].element_type != ElementType::Empty {
                                        continue;
                                    }

                                    if y + 1 < height {
                                        let down_check_idx = self.grid.get_index(nx, y + 1);
                                        if self.grid.current_frame[down_check_idx].element_type == ElementType::Empty
                                            && self.grid.next_frame[down_check_idx].element_type == ElementType::Empty {
                                            self.grid.next_frame[check_idx] = cell;
                                            moved = true;
                                            break;
                                        }
                                    }

                                    if i == disp_rate || (nx == 0 || nx == width - 1) {
                                        self.grid.next_frame[check_idx] = cell;
                                        moved = true;
                                        break;
                                    }
                                }
                                if moved { break; }
                            }
                        }

                        if !moved {
                            if self.grid.next_frame[current_idx].element_type == ElementType::Empty {
                                self.grid.next_frame[current_idx] = cell;
                            }
                        }
                    }

                    ElementType::Wall => {
                        self.grid.next_frame[current_idx] = cell;
                    }

                    ElementType::Fire => {
                        let mut temp = cell.temp;
                        if temp <= 25.0 {
                            self.grid.next_frame[current_idx] = Cell::empty();
                            continue;
                        }

                        // radiates 4.0 first for each neighbour
                        // each neighbour absorbs a % of radiation
                        temp -= FIRE_RADIATE;
                        let mut new_cell = cell;
                        new_cell.temp = temp;

                        let neighbours = [
                            (Some(x), y.checked_sub(1)), //up
                            (Some(x + 1), Some(y)), //right
                            (Some(x), Some(y + 1)), // down
                            (x.checked_sub(1), Some(y)), //left
                        ];

                        for (nx, ny) in neighbours {
                            let Some(nx) = nx else { continue; };
                            let Some(ny) = ny else { continue; };
                            if nx >= width || ny >= height { continue; };

                            let n_idx = self.grid.get_index(nx, ny);
                            let n_type = self.grid.current_frame[n_idx].element_type;
                            let heat_coeff = HEAT_ABS_INDEX[n_type as usize];
                            let gain = heat_coeff;

                            self.grid.next_frame[n_idx].temp += gain;

                            //todo: water -> steam logic at 100.0
                        }

                        let mut moved = false;
                        if y > 0 {
                            self.rng_state ^= self.rng_state << 13;
                            self.rng_state ^= self.rng_state >> 7;
                            self.rng_state ^= self.rng_state << 17;

                            let choice = self.rng_state % 3;

                            match choice {
                                0 => {
                                    let target_idx = self.grid.get_index(x, y - 1);
                                    if self.grid.current_frame[target_idx].element_type == ElementType::Empty {
                                        self.grid.next_frame[current_idx] = Cell::empty();
                                        self.grid.next_frame[target_idx] = new_cell;
                                        moved = true;
                                    } 
                                },
                                1 => {
                                    if self.grid.current_frame[self.grid.get_index(x - 1, y - 1)].element_type == ElementType::Empty
                                        && self.grid.current_frame[self.grid.get_index(x - 1, y)].element_type == ElementType::Empty {
                                        self.grid.next_frame[current_idx] = Cell::empty();
                                        let target_idx = self.grid.get_index(x - 1, y - 1);
                                        self.grid.next_frame[target_idx] = new_cell;
                                        moved = true;
                                    } 
                                },
                                _ => {
                                    if self.grid.current_frame[self.grid.get_index(x + 1, y - 1)].element_type == ElementType::Empty
                                        && self.grid.current_frame[self.grid.get_index(x + 1, y)].element_type == ElementType::Empty {
                                        self.grid.next_frame[current_idx] = Cell::empty();
                                        let target_idx = self.grid.get_index(x + 1, y - 1);
                                        self.grid.next_frame[target_idx] = new_cell;
                                        moved = true;
                                    } 
                                },
                            };
                       }

                        if !moved {
                            self.grid.next_frame[current_idx] = new_cell;
                        }
                    }

                    ElementType::Steam => {
                        self.grid.next_frame[current_idx] = cell;
                    }

                    ElementType::Oil => {
                        self.grid.next_frame[current_idx] = cell;
                    }

                    _ => {},
                }
            }
        }

        self.grid.swap_buffers();
    }

    fn apply_heat(&mut self) {
        let cfg = self.heat;

        for i in 0..self.grid.heat.len() {
            let added = self.grid.heat[i];
            if added != 0.0 {
                let cell = &mut self.grid.next_frame[i];
                if added != 0.0 {
                    let cell = &mut self.grid.next_frame[i];
                    cell.temp = (cell.temp + added).min(cfg.max_temp);
                }

                let cell = &mut self.grid.next_frame[i];
                if cell.element_type == ElementType::Fire {
                    continue;
                }

                cell.temp = cfg.ambient_temp + (cell.temp - cfg.ambient_temp) * cfg.cooling_factor;

                match cell.element_type {
                    ElementType::Oil if cell.temp >= cfg.ignition_temp => {
                        *cell = Cell {
                            element_type: ElementType::Fire,
                            color: ElementType::Fire.color(),
                            vel_y: 0.0,
                            temp: cfg.fire_spawn_temp,
                        };
                    }
                    ElementType::Water if cell.temp >= cfg.water_evap_temp => {
                        *cell = Cell {
                            element_type: ElementType::Steam,
                            color: ElementType::Steam.color(),
                            vel_y: 0.0,
                            temp: cfg.steam_temp,
                        };
                    }
                    ElementType::Steam if cell.temp <= cfg.steam_condense_temp => {
                        *cell = Cell {
                            element_type: ElementType::Water,
                            color: ElementType::Water.color(),
                            vel_y: 0.0,
                            temp: cfg.ambient_temp,
                        };
                    }
                    _ => {}
                }
            }

            self.grid.heat.fill(0.0);
        }
    }
}