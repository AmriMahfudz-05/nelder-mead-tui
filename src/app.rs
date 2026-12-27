// app.rs - Terminal User Interface with Interactive 2D & 3D, TrueColor & Manual Controls
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols,
    text::{Line as TuiLine, Span},
    widgets::{
        Axis, Block, Borders, Cell, Chart, Dataset, GraphType, Paragraph, Row, Table, Tabs,
    },
    Frame,
};
use crate::optimizer::{
    BatchOptimizationResult, ObjectiveFunction, OptimizationAlgorithm, OptimizerConfig,
};

#[derive(PartialEq, Clone, Debug)]
pub enum InputPrompt {
    None,
    Dimension(String),
    Candidates(String),
}

// ================= DCAT-STYLE SUBPIXEL 24-BIT TRUECOLOR RASTERIZER =================
fn colormap_rgb(t: f64) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    if t < 0.22 {
        let f = t / 0.22;
        (
            (18.0 * (1.0 - f) + 30.0 * f) as u8,
            (30.0 * (1.0 - f) + 120.0 * f) as u8,
            (120.0 * (1.0 - f) + 210.0 * f) as u8,
        )
    } else if t < 0.48 {
        let f = (t - 0.22) / 0.26;
        (
            (30.0 * (1.0 - f) + 34.0 * f) as u8,
            (120.0 * (1.0 - f) + 197.0 * f) as u8,
            (210.0 * (1.0 - f) + 94.0 * f) as u8,
        )
    } else if t < 0.75 {
        let f = (t - 0.48) / 0.27;
        (
            (34.0 * (1.0 - f) + 234.0 * f) as u8,
            (197.0 * (1.0 - f) + 179.0 * f) as u8,
            (94.0 * (1.0 - f) + 8.0 * f) as u8,
        )
    } else {
        let f = (t - 0.75) / 0.25;
        (
            (234.0 * (1.0 - f) + 239.0 * f) as u8,
            (179.0 * (1.0 - f) + 68.0 * f) as u8,
            (8.0 * (1.0 - f) + 68.0 * f) as u8,
        )
    }
}

struct SurfaceRasterizer {
    width: usize,
    height: usize,
    color_buf: Vec<(u8, u8, u8)>,
    z_buf: Vec<f64>,
}

impl SurfaceRasterizer {
    fn new(width: usize, height: usize) -> Self {
        let total = width * height;
        Self {
            width,
            height,
            color_buf: vec![(15, 23, 42); total],
            z_buf: vec![f64::INFINITY; total],
        }
    }

    fn draw_pixel(&mut self, x: i32, y: i32, z: f64, color: (u8, u8, u8)) {
        if x >= 0 && (x as usize) < self.width && y >= 0 && (y as usize) < self.height {
            let idx = (x as usize) + (y as usize) * self.width;
            if z <= self.z_buf[idx] {
                self.z_buf[idx] = z;
                self.color_buf[idx] = color;
            }
        }
    }

    fn draw_line_3d(&mut self, p0: [f64; 3], p1: [f64; 3], color: (u8, u8, u8)) {
        let x0 = p0[0].round() as i32;
        let y0 = p0[1].round() as i32;
        let x1 = p1[0].round() as i32;
        let y1 = p1[1].round() as i32;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        let steps = (dx.max(dy) as f64).max(1.0);
        let mut step = 0.0;

        let mut cx = x0;
        let mut cy = y0;

        loop {
            let t = (step / steps).clamp(0.0, 1.0);
            let z = p0[2] * (1.0 - t) + p1[2] * t;
            self.draw_pixel(cx, cy, z, color);

            if cx == x1 && cy == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                cx += sx;
            }
            if e2 < dx {
                err += dx;
                cy += sy;
            }
            step += 1.0;
        }
    }

    fn draw_triangle(&mut self, p0: [f64; 3], p1: [f64; 3], p2: [f64; 3], color: (u8, u8, u8)) {
        let w = self.width as i32;
        let h = self.height as i32;

        let min_x = ((p0[0].min(p1[0]).min(p2[0])).floor() as i32).clamp(0, w - 1);
        let max_x = ((p0[0].max(p1[0]).max(p2[0])).ceil() as i32).clamp(0, w - 1);
        let min_y = ((p0[1].min(p1[1]).min(p2[1])).floor() as i32).clamp(0, h - 1);
        let max_y = ((p0[1].max(p1[1]).max(p2[1])).ceil() as i32).clamp(0, h - 1);

        let det = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]);
        if det.abs() < 1e-7 {
            return;
        }
        let inv_det = 1.0 / det;

        for y in min_y..=max_y {
            let py = y as f64;
            for x in min_x..=max_x {
                let px = x as f64;
                let w0 = ((p1[1] - p2[1]) * (px - p2[0]) + (p2[0] - p1[0]) * (py - p2[1])) * inv_det;
                let w1 = ((p2[1] - p0[1]) * (px - p2[0]) + (p0[0] - p2[0]) * (py - p2[1])) * inv_det;
                let w2 = 1.0 - w0 - w1;

                if w0 >= -0.001 && w1 >= -0.001 && w2 >= -0.001 {
                    let depth = w0 * p0[2] + w1 * p1[2] + w2 * p2[2];
                    let idx = (x as usize) + (y as usize) * self.width;
                    if depth < self.z_buf[idx] {
                        self.z_buf[idx] = depth;
                        self.color_buf[idx] = color;
                    }
                }
            }
        }
    }

    fn blit_to_ratatui(&self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        let cols = (area.width as usize).min(self.width);
        let rows = (area.height as usize).min(self.height / 2);

        for r in 0..rows {
            let y_top = r * 2;
            let y_bot = y_top + 1;
            let target_y = area.top() + r as u16;

            for c in 0..cols {
                let target_x = area.left() + c as u16;
                let top_rgb = self.color_buf[c + y_top * self.width];
                let bot_rgb = if y_bot < self.height {
                    self.color_buf[c + y_bot * self.width]
                } else {
                    top_rgb
                };

                let cell = &mut buf[(target_x, target_y)];
                cell.set_symbol("▀");
                cell.set_fg(Color::Rgb(top_rgb.0, top_rgb.1, top_rgb.2));
                cell.set_bg(Color::Rgb(bot_rgb.0, bot_rgb.1, bot_rgb.2));
            }
        }
    }
}

pub struct TuiApp {
    pub selected_algorithm: OptimizationAlgorithm,
    pub selected_func: ObjectiveFunction,
    pub dimension: usize,
    pub num_candidates: usize,
    pub max_iterations: usize,
    pub tolerance_exp: f64,
    pub use_adaptive_params: bool,
    pub multi_start_visual: bool,

    pub result: Option<BatchOptimizationResult>,
    pub selected_tab: usize,
    pub should_quit: bool,

    // Animation & Stepping
    pub anim_step: usize,
    pub is_playing: bool,
    pub anim_delay_ms: u64, // Kecepatan animasi (default 75ms)

    // Mode Input Manual (Ketik angka bebas)
    pub input_prompt: InputPrompt,

    // 2D Camera: Zoom & Pan manual pada titik yang diinginkan
    pub cam_2d_center: (f64, f64),
    pub cam_2d_span: f64,
    pub last_2d_bounds: (f64, f64),

    // 3D Orbit Camera angles (yaw, pitch & zoom)
    pub yaw_3d: f64,
    pub pitch_3d: f64,
    pub zoom_3d: f64,
    pub auto_orbit_3d: bool,
}

impl Default for TuiApp {
    fn default() -> Self {
        let func = ObjectiveFunction::Rosenbrock;
        let bounds = func.domain_bounds();
        let span = bounds.1 - bounds.0;
        let center = (0.5 * (bounds.0 + bounds.1), 0.5 * (bounds.0 + bounds.1));

        let mut app = Self {
            selected_algorithm: OptimizationAlgorithm::NelderMead,
            selected_func: func,
            dimension: 20,
            num_candidates: 1,
            max_iterations: 1500,
            tolerance_exp: -8.0,
            use_adaptive_params: true,
            multi_start_visual: true,
            result: None,
            selected_tab: 0,
            should_quit: false,
            anim_step: 0,
            is_playing: true,
            anim_delay_ms: 75,
            input_prompt: InputPrompt::None,
            cam_2d_center: center,
            cam_2d_span: span,
            last_2d_bounds: bounds,
            yaw_3d: 0.65,
            pitch_3d: 0.85,
            zoom_3d: 1.0,
            auto_orbit_3d: false,
        };
        app.run_simulation();
        app
    }
}

impl TuiApp {
    pub fn run_simulation(&mut self) {
        let config = OptimizerConfig {
            algorithm: self.selected_algorithm,
            func: self.selected_func,
            dim: self.dimension,
            num_candidates: self.num_candidates,
            max_iter: self.max_iterations,
            tol: 10.0f64.powf(self.tolerance_exp),
            use_adaptive_params: self.use_adaptive_params,
        };
        self.result = Some(config.run_parallel());
        self.anim_step = 0;

        let bounds = self.selected_func.domain_bounds();
        if self.last_2d_bounds != bounds {
            self.reset_2d_camera();
            self.last_2d_bounds = bounds;
        }
    }

    pub fn reset_2d_camera(&mut self) {
        let bounds = self.selected_func.domain_bounds();
        self.cam_2d_span = bounds.1 - bounds.0;
        self.cam_2d_center = (0.5 * (bounds.0 + bounds.1), 0.5 * (bounds.0 + bounds.1));
    }

    pub fn zoom_2d_at(&mut self, factor: f64, cursor_frac: (f64, f64)) {
        let bounds = self.selected_func.domain_bounds();
        let max_span = (bounds.1 - bounds.0) * 4.0;
        let min_span = (bounds.1 - bounds.0) * 0.01;

        let old_span = self.cam_2d_span;
        let new_span = (old_span * factor).clamp(min_span, max_span);

        // Titik dunia di bawah kursor saat ini:
        let wx = (self.cam_2d_center.0 - old_span / 2.0) + cursor_frac.0 * old_span;
        let wy = (self.cam_2d_center.1 + old_span / 2.0) - cursor_frac.1 * old_span;

        // Pertahankan titik dunia tersebut tepat di bawah kursor setelah zoom:
        self.cam_2d_center.0 = wx - (cursor_frac.0 - 0.5) * new_span;
        self.cam_2d_center.1 = wy - (0.5 - cursor_frac.1) * new_span;
        self.cam_2d_span = new_span;
    }

    pub fn pan_2d(&mut self, d_frac_x: f64, d_frac_y: f64) {
        self.cam_2d_center.0 -= d_frac_x * self.cam_2d_span;
        self.cam_2d_center.1 += d_frac_y * self.cam_2d_span;
    }

    pub fn speed_up(&mut self) {
        self.anim_delay_ms = (self.anim_delay_ms * 10 / 14).max(10);
    }

    pub fn slow_down(&mut self) {
        self.anim_delay_ms = (self.anim_delay_ms * 14 / 10).clamp(15, 600);
    }

    pub fn tick(&mut self) {
        if self.auto_orbit_3d {
            self.yaw_3d += 0.025;
            if self.yaw_3d > std::f64::consts::PI * 2.0 {
                self.yaw_3d -= std::f64::consts::PI * 2.0;
            }
        }
        if self.is_playing {
            if let Some(res) = &self.result {
                if res.max_steps > 0 {
                    self.anim_step = (self.anim_step + 1) % res.max_steps;
                }
            }
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let size = frame.area();

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header
                Constraint::Min(12),   // Body
                Constraint::Length(3), // Status Bar
            ])
            .split(size);

        self.draw_header(frame, chunks[0]);
        self.draw_body(frame, chunks[1]);
        self.draw_status_bar(frame, chunks[2]);

        // Gambar dialog modal input jika pengguna sedang mengetik manual
        self.draw_input_modal(frame, size);
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let speed_ratio = 75.0 / (self.anim_delay_ms as f64);
        let header_text = vec![
            TuiLine::from(vec![
                Span::styled(" Simulasi Optimasi ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("[{}]", self.selected_algorithm.name()),
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
            ]),
            TuiLine::from(vec![
                Span::raw(" [Spasi]: "),
                Span::styled(if self.is_playing { "Jeda" } else { "Play" }, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(" | [</>]: Kec ("),
                Span::styled(format!("{:.1}x", speed_ratio), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(") | [g]: Algoritma | [f]: Fungsi | [d]: Dim | [k]: Kand | [m]: Multi | [q]: Keluar"),
            ]),
        ];

        let header = Paragraph::new(header_text)
            .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::Blue)));
        frame.render_widget(header, area);
    }

    fn draw_body(&mut self, frame: &mut Frame, area: Rect) {
        let body_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(36), // Parameter panel
                Constraint::Min(30),    // Visualisasi Canvas & Charts
            ])
            .split(area);

        self.draw_parameters(frame, body_chunks[0]);
        self.draw_views(frame, body_chunks[1]);
    }

    fn draw_parameters(&self, frame: &mut Frame, area: Rect) {
        let f_name = self.selected_func.name();
        let f_formula = self.selected_func.formula(self.dimension);
        let speed_ratio = 75.0 / (self.anim_delay_ms as f64);

        let (param_label, param_value) = match self.selected_algorithm {
            OptimizationAlgorithm::NelderMead => (
                "Koefisien:    ",
                if self.use_adaptive_params { "Adaptif Gao-Han" } else { "Standar" },
            ),
            OptimizationAlgorithm::ConjugateGradient => (
                "Varian CG:    ",
                if self.use_adaptive_params { "Polak-Ribiere+" } else { "Fletcher-Reeves" },
            ),
        };

        let single_label = match self.selected_algorithm {
            OptimizationAlgorithm::NelderMead => "Simplex Tunggal",
            OptimizationAlgorithm::ConjugateGradient => "Kandidat Tunggal",
        };

        let mut lines = vec![
            TuiLine::from(vec![
                Span::styled("Algoritma: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(self.selected_algorithm.short_name(), Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)),
                Span::styled(" [g]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(vec![
                Span::styled("Fungsi:    ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(f_name, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(" [f]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(Span::styled(format!("  {}", f_formula), Style::default().fg(Color::DarkGray))),
            TuiLine::from(""),
            TuiLine::from(vec![
                Span::styled("Dimensi (D):  ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} D", self.dimension), Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(" ['d' / +/-]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(vec![
                Span::styled("Kandidat (K): ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} titik", self.num_candidates), Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
                Span::styled(" ['k' / [/]]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(vec![
                Span::styled("Animasi Step: ", Style::default().fg(Color::White)),
                Span::styled(
                    format!("{}/{}", self.anim_step, self.result.as_ref().map(|r| r.max_steps).unwrap_or(0)),
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                ),
            ]),
            TuiLine::from(vec![
                Span::styled("Kecepatan:    ", Style::default().fg(Color::White)),
                Span::styled(
                    format!("{:.2}x ({}ms)", speed_ratio, self.anim_delay_ms),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" [< / >]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(vec![
                Span::styled("Multi-start:  ", Style::default().fg(Color::White)),
                Span::styled(
                    if self.multi_start_visual { "AKTIF" } else { single_label },
                    Style::default().fg(if self.multi_start_visual { Color::Green } else { Color::Yellow }),
                ),
                Span::styled(" [m]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(vec![
                Span::styled(param_label, Style::default().fg(Color::White)),
                Span::styled(param_value, Style::default().fg(Color::Cyan)),
                Span::styled(" [a]", Style::default().fg(Color::DarkGray)),
            ]),
            TuiLine::from(""),
        ];

        match self.selected_algorithm {
            OptimizationAlgorithm::NelderMead => {
                lines.push(TuiLine::from(vec![
                    Span::styled("Legenda: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Span::styled("B", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::raw("(Hijau) "),
                    Span::styled("M", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                    Span::raw("(Kng) "),
                    Span::styled("W", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::raw("(Mrh)"),
                ]));
                lines.push(TuiLine::from(vec![
                    Span::styled("  B: Terbaik  M: Tengah  W: Buruk", Style::default().fg(Color::DarkGray)),
                ]));
            }
            OptimizationAlgorithm::ConjugateGradient => {
                lines.push(TuiLine::from(vec![
                    Span::styled("Legenda: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Span::styled("X", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::raw("(Posisi) "),
                    Span::styled("S", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::raw("(Awal)"),
                ]));
                lines.push(TuiLine::from(vec![
                    Span::styled("  Garis ungu: jejak gradien", Style::default().fg(Color::DarkGray)),
                ]));
            }
        }

        lines.push(TuiLine::from(""));
        lines.push(TuiLine::from(vec![
            Span::styled("Navigasi 2D: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled("Scroll zoom, Drag geser, [r] reset", Style::default().fg(Color::DarkGray)),
        ]));

        let param_box = Paragraph::new(lines)
            .block(Block::default().title(" Parameter ").borders(Borders::ALL).border_style(Style::default().fg(Color::White)));
        frame.render_widget(param_box, area);
    }

    fn draw_views(&self, frame: &mut Frame, area: Rect) {
        let view_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Tab header
                Constraint::Min(5),    // Konten tab
            ])
            .split(area);

        let titles = vec![
            "[1] Visual 2D",
            "[2] Visual 3D",
            "[3] Konvergensi",
            "[4] Top 10",
            "[5] Performa & SIMD",
        ];
        let tabs = Tabs::new(titles)
            .select(self.selected_tab)
            .block(Block::default().borders(Borders::ALL))
            .style(Style::default().fg(Color::White))
            .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
        frame.render_widget(tabs, view_chunks[0]);

        match self.selected_tab {
            0 => self.draw_2d_contour(frame, view_chunks[1]),
            1 => self.draw_3d_surface(frame, view_chunks[1]),
            2 => self.draw_convergence_chart(frame, view_chunks[1]),
            3 => self.draw_leaderboard_table(frame, view_chunks[1]),
            4 => self.draw_system_stats(frame, view_chunks[1]),
            _ => {}
        }
    }

    // 1. VISUAL 2D KONTUR BERWARNA 24-BIT TRUECOLOR DENGAN MANUAL ZOOM & PAN
    fn draw_2d_contour(&self, frame: &mut Frame, area: Rect) {
        let zoom_ratio = (self.last_2d_bounds.1 - self.last_2d_bounds.0) / self.cam_2d_span;
        let block = Block::default()
            .title(format!(
                " Visual 2D [Zoom: {:.1}x | Scroll: Zoom Kursor | Drag: Geser | [r] Reset] ",
                zoom_ratio
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Green));
        let inner_area = block.inner(area);
        frame.render_widget(block, area);

        if inner_area.width < 4 || inner_area.height < 4 {
            return;
        }

        let pw = inner_area.width as usize;
        let ph = (inner_area.height as usize) * 2;
        let mut rast = SurfaceRasterizer::new(pw, ph);

        let step = self.anim_step;
        let func = self.selected_func;

        let (min_z, max_z): (f64, f64) = match func {
            ObjectiveFunction::Rosenbrock => (0.0, 150.0),
            ObjectiveFunction::Sphere => (0.0, 18.0),
            ObjectiveFunction::Rastrigin => (0.0, 45.0),
            ObjectiveFunction::Ackley => (0.0, 20.0),
        };
        let z_range = (max_z - min_z).max(1e-4f64);

        // Kamera 2D: Center dan Span
        let (cx, cy) = self.cam_2d_center;
        let span = self.cam_2d_span;
        let x_min = cx - span / 2.0;
        let y_max = cy + span / 2.0;

        // 1. Render piksel heatmap 2D bergradasi halus
        for py in 0..ph {
            let wy = y_max - (py as f64 / ph as f64) * span;
            for px in 0..pw {
                let wx = x_min + (px as f64 / pw as f64) * span;
                let z = func.eval_z(wx, wy);
                let t = ((z - min_z) / z_range).clamp(0.0, 1.0);
                rast.color_buf[px + py * pw] = colormap_rgb(t);
            }
        }

        // Koordinat dunia ke pixel space 2D
        let to_px = |wx: f64, wy: f64| -> (f64, f64) {
            let px = ((wx - x_min) / span) * (pw as f64);
            let py = ((y_max - wy) / span) * (ph as f64);
            (px, py)
        };

        // 2. Render simplex candidates (Nelder-Mead) atau trajectory (Conjugate Gradient) di 2D
        let mut text_markers = Vec::new();

        if let Some(res) = &self.result {
            let cand_limit = if self.multi_start_visual { res.candidates.len() } else { 1 };
            match res.algorithm {
                OptimizationAlgorithm::NelderMead => {
                    for ci in 0..cand_limit {
                        let cand = &res.candidates[ci];
                        if cand.simplex_history.is_empty() { continue; }
                        let cur_idx = step.min(cand.simplex_history.len() - 1);
                        let s = cand.simplex_history[cur_idx];
                        let is_best = ci == 0;

                        let p0 = to_px(s[0][0], s[0][1]);
                        let p1 = to_px(s[1][0], s[1][1]);
                        let p2 = to_px(s[2][0], s[2][1]);

                        // Segitiga
                        let tri_col = if is_best { (34, 197, 94) } else { (56, 189, 248) };
                        rast.draw_triangle([p0.0, p0.1, 0.0], [p1.0, p1.1, 0.0], [p2.0, p2.1, 0.0], tri_col);

                        let edge_col = (255, 255, 255);
                        rast.draw_line_3d([p0.0, p0.1, 0.0], [p1.0, p1.1, 0.0], edge_col);
                        rast.draw_line_3d([p1.0, p1.1, 0.0], [p2.0, p2.1, 0.0], edge_col);
                        rast.draw_line_3d([p2.0, p2.1, 0.0], [p0.0, p0.1, 0.0], edge_col);

                        // Titik sudut: huruf B (hijau), M (kuning), W (merah)
                        text_markers.push((p0.0, p0.1, "B", Color::Green));
                        text_markers.push((p1.0, p1.1, "M", Color::Yellow));
                        text_markers.push((p2.0, p2.1, "W", Color::Red));

                        // Jejak centroid
                        let trail_len = cur_idx.min(25);
                        if trail_len > 1 {
                            for ti in 0..trail_len - 1 {
                                let s_a = cand.simplex_history[cur_idx - ti];
                                let s_b = cand.simplex_history[cur_idx - ti - 1];
                                let ca = to_px((s_a[0][0] + s_a[1][0] + s_a[2][0]) / 3.0, (s_a[0][1] + s_a[1][1] + s_a[2][1]) / 3.0);
                                let cb = to_px((s_b[0][0] + s_b[1][0] + s_b[2][0]) / 3.0, (s_b[0][1] + s_b[1][1] + s_b[2][1]) / 3.0);
                                let col = if is_best { (240, 0, 255) } else { (56, 189, 248) };
                                rast.draw_line_3d([ca.0, ca.1, 0.0], [cb.0, cb.1, 0.0], col);
                            }
                        }
                    }
                }
                OptimizationAlgorithm::ConjugateGradient => {
                    let max_trail = if cand_limit <= 20 { 120 } else { 30 };
                    for ci in 0..cand_limit {
                        let cand = &res.candidates[ci];
                        if cand.path_history.is_empty() { continue; }
                        let cur_idx = step.min(cand.path_history.len() - 1);
                        let is_best = ci == 0;

                        let trail_start = cur_idx.saturating_sub(max_trail);
                        let line_col = if is_best { (240, 0, 255) } else { (56, 189, 248) };
                        for ti in trail_start..cur_idx {
                            let pa = to_px(cand.path_history[ti][0], cand.path_history[ti][1]);
                            let pb = to_px(cand.path_history[ti + 1][0], cand.path_history[ti + 1][1]);
                            rast.draw_line_3d([pa.0, pa.1, 0.0], [pb.0, pb.1, 0.0], line_col);
                        }

                        if is_best || cand_limit <= 20 {
                            let ps = to_px(cand.path_history[0][0], cand.path_history[0][1]);
                            text_markers.push((ps.0, ps.1, "S", Color::Cyan));
                        }
                        let pc = to_px(cand.path_history[cur_idx][0], cand.path_history[cur_idx][1]);
                        text_markers.push((pc.0, pc.1, "X", if is_best { Color::Green } else { Color::Cyan }));
                    }
                }
            }
        }

        // Bintang Optimum
        let bounds = self.selected_func.domain_bounds();
        let opt_coord = if bounds.1 >= 1.0 && func == ObjectiveFunction::Rosenbrock { (1.0, 1.0) } else { (0.0, 0.0) };
        let opt_p = to_px(opt_coord.0, opt_coord.1);
        text_markers.push((opt_p.0, opt_p.1, "★", Color::Yellow));

        // Blit framebuffer ke ratatui
        let buf = frame.buffer_mut();
        rast.blit_to_ratatui(inner_area, buf);

        // Overlay huruf-huruf berwarna B (hijau), M (kuning), W (merah) langsung ke terminal cell!
        for (px, py, sym, col) in text_markers {
            if px < 0.0 || py < 0.0 { continue; }
            let col_idx = inner_area.left() + (px.round() as u16);
            let row_idx = inner_area.top() + ((py / 2.0).round() as u16);
            if col_idx < inner_area.right() && row_idx < inner_area.bottom() {
                let cell = &mut buf[(col_idx, row_idx)];
                cell.set_symbol(sym);
                cell.set_style(Style::default().fg(col).add_modifier(Modifier::BOLD));
            }
        }
    }

    // 2. VISUAL 3D PERMUKAAN PADAT (dcat-style) DENGAN HURUF B, M, W
    fn draw_3d_surface(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .title(" Visual 3D : Putar 360°, [Scroll] Zoom, [o] Auto-Orbit ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner_area = block.inner(area);
        frame.render_widget(block, area);

        if inner_area.width < 4 || inner_area.height < 4 {
            return;
        }

        let pw = inner_area.width as usize;
        let ph = (inner_area.height as usize) * 2;
        let mut rast = SurfaceRasterizer::new(pw, ph);

        let bounds = self.selected_func.domain_bounds();
        let step = self.anim_step;
        let yaw = self.yaw_3d;
        let pitch = self.pitch_3d;
        let func = self.selected_func;
        let zoom = self.zoom_3d;

        let project_pixel = move |wx: f64, wy: f64, wz: f64| -> [f64; 3] {
            let span_x = bounds.1 - bounds.0;
            let nx = ((wx - bounds.0) / span_x - 0.5) * 3.2 * zoom;
            let ny = ((wy - bounds.0) / span_x - 0.5) * 3.2 * zoom;
            let nz = (wz - 1.0) * 0.9 * zoom;

            let x1 = nx * yaw.cos() - ny * yaw.sin();
            let y1 = nx * yaw.sin() + ny * yaw.cos();
            let z1 = nz;

            let x2 = x1;
            let y2 = y1 * pitch.sin() - z1 * pitch.cos();
            let z_depth = y1 * pitch.cos() + z1 * pitch.sin();

            let px = (x2 + 2.5) / 5.0 * (pw as f64);
            let py = (2.5 - y2) / 5.0 * (ph as f64);
            [px, py, z_depth]
        };

        // Rasterize Permukaan 3D Padat
        let grid_n = 26;
        let span = bounds.1 - bounds.0;
        let d_step = span / (grid_n as f64);

        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for i in 0..=grid_n {
            let u = bounds.0 + (i as f64) * d_step;
            for j in 0..=grid_n {
                let v = bounds.0 + (j as f64) * d_step;
                let z = func.eval_z(u, v);
                if z < min_z { min_z = z; }
                if z > max_z { max_z = z; }
            }
        }
        let z_range = (max_z - min_z).max(1e-4f64);

        let light = [-0.55f64, 0.78, -0.45];
        let inv_l = 1.0 / (light[0].powi(2) + light[1].powi(2) + light[2].powi(2)).sqrt();
        let (lx, ly, lz) = (light[0] * inv_l, light[1] * inv_l, light[2] * inv_l);

        for i in 0..grid_n {
            let u0 = bounds.0 + (i as f64) * d_step;
            let u1 = bounds.0 + ((i + 1) as f64) * d_step;
            for j in 0..grid_n {
                let v0 = bounds.0 + (j as f64) * d_step;
                let v1 = bounds.0 + ((j + 1) as f64) * d_step;

                let z00 = func.eval_z(u0, v0);
                let z10 = func.eval_z(u1, v0);
                let z11 = func.eval_z(u1, v1);
                let z01 = func.eval_z(u0, v1);

                let p00 = project_pixel(u0, v0, z00);
                let p10 = project_pixel(u1, v0, z10);
                let p11 = project_pixel(u1, v1, z11);
                let p01 = project_pixel(u0, v1, z01);

                let e1 = [p10[0] - p00[0], p10[1] - p00[1], p10[2] - p00[2]];
                let e2 = [p11[0] - p00[0], p11[1] - p00[1], p11[2] - p00[2]];
                let nx = e1[1] * e2[2] - e1[2] * e2[1];
                let ny = e1[2] * e2[0] - e1[0] * e2[2];
                let nz = e1[0] * e2[1] - e1[1] * e2[0];
                let inv_n = 1.0 / (nx.powi(2) + ny.powi(2) + nz.powi(2)).sqrt().max(1e-6);

                let dot = (nx * inv_n * lx + ny * inv_n * ly + nz * inv_n * lz).abs();
                let intensity = 0.35 + 0.65 * dot;

                let avg_z = (z00 + z10 + z11 + z01) * 0.25;
                let t = (avg_z - min_z) / z_range;
                let (br, bg, bb) = colormap_rgb(t);

                let shade_rgb = (
                    (br as f64 * intensity).clamp(0.0, 255.0) as u8,
                    (bg as f64 * intensity).clamp(0.0, 255.0) as u8,
                    (bb as f64 * intensity).clamp(0.0, 255.0) as u8,
                );

                rast.draw_triangle(p00, p10, p11, shade_rgb);
                rast.draw_triangle(p00, p11, p01, shade_rgb);
            }
        }

        // Render 3D Simplexes atau Conjugate Gradient Trajectories
        let mut text_markers = Vec::new();

        if let Some(res) = &self.result {
            let cand_limit = if self.multi_start_visual { res.candidates.len() } else { 1 };
            match res.algorithm {
                OptimizationAlgorithm::NelderMead => {
                    for ci in 0..cand_limit {
                        let cand = &res.candidates[ci];
                        if cand.simplex_history.is_empty() { continue; }
                        let cur_idx = step.min(cand.simplex_history.len() - 1);
                        let s = cand.simplex_history[cur_idx];
                        let is_best = ci == 0;

                        let z0 = func.eval_z(s[0][0], s[0][1]);
                        let z1 = func.eval_z(s[1][0], s[1][1]);
                        let z2 = func.eval_z(s[2][0], s[2][1]);

                        let mut p0 = project_pixel(s[0][0], s[0][1], z0);
                        let mut p1 = project_pixel(s[1][0], s[1][1], z1);
                        let mut p2 = project_pixel(s[2][0], s[2][1], z2);
                        p0[2] -= 0.05; p1[2] -= 0.05; p2[2] -= 0.05;

                        let tri_col = if is_best { (34, 197, 94) } else { (56, 189, 248) };
                        rast.draw_triangle(p0, p1, p2, tri_col);

                        let edge_col = (255, 255, 255);
                        rast.draw_line_3d(p0, p1, edge_col);
                        rast.draw_line_3d(p1, p2, edge_col);
                        rast.draw_line_3d(p2, p0, edge_col);

                        // Titik sudut: huruf B (hijau), M (kuning), W (merah)
                        text_markers.push((p0[0], p0[1], "B", Color::Green));
                        text_markers.push((p1[0], p1[1], "M", Color::Yellow));
                        text_markers.push((p2[0], p2[1], "W", Color::Red));

                        // 3D Centroid Trail
                        let trail_len = cur_idx.min(25);
                        if trail_len > 1 {
                            for ti in 0..trail_len - 1 {
                                let s_a = cand.simplex_history[cur_idx - ti];
                                let s_b = cand.simplex_history[cur_idx - ti - 1];
                                let ca = [(s_a[0][0] + s_a[1][0] + s_a[2][0]) / 3.0, (s_a[0][1] + s_a[1][1] + s_a[2][1]) / 3.0];
                                let cb = [(s_b[0][0] + s_b[1][0] + s_b[2][0]) / 3.0, (s_b[0][1] + s_b[1][1] + s_b[2][1]) / 3.0];
                                let za = func.eval_z(ca[0], ca[1]);
                                let zb = func.eval_z(cb[0], cb[1]);
                                let mut pa = project_pixel(ca[0], ca[1], za);
                                let mut pb = project_pixel(cb[0], cb[1], zb);
                                pa[2] -= 0.03; pb[2] -= 0.03;
                                let col = if is_best { (240, 0, 255) } else { (56, 189, 248) };
                                rast.draw_line_3d(pa, pb, col);
                            }
                        }
                    }
                }
                OptimizationAlgorithm::ConjugateGradient => {
                    let max_trail = if cand_limit <= 20 { 120 } else { 30 };
                    for ci in 0..cand_limit {
                        let cand = &res.candidates[ci];
                        if cand.path_history.is_empty() { continue; }
                        let cur_idx = step.min(cand.path_history.len() - 1);
                        let is_best = ci == 0;

                        let trail_start = cur_idx.saturating_sub(max_trail);
                        let col = if is_best { (240, 0, 255) } else { (56, 189, 248) };
                        for ti in trail_start..cur_idx {
                            let a = cand.path_history[ti];
                            let b = cand.path_history[ti + 1];
                            let mut pa = project_pixel(a[0], a[1], func.eval_z(a[0], a[1]));
                            let mut pb = project_pixel(b[0], b[1], func.eval_z(b[0], b[1]));
                            pa[2] -= 0.04; pb[2] -= 0.04;
                            rast.draw_line_3d(pa, pb, col);
                        }

                        if is_best || cand_limit <= 20 {
                            let s0 = cand.path_history[0];
                            let ps = project_pixel(s0[0], s0[1], func.eval_z(s0[0], s0[1]));
                            text_markers.push((ps[0], ps[1], "S", Color::Cyan));
                        }
                        let sc = cand.path_history[cur_idx];
                        let pc = project_pixel(sc[0], sc[1], func.eval_z(sc[0], sc[1]));
                        text_markers.push((pc[0], pc[1], "X", if is_best { Color::Green } else { Color::Cyan }));
                    }
                }
            }
        }

        // Bintang Optimum
        let opt_coord = if bounds.1 >= 1.0 && func == ObjectiveFunction::Rosenbrock { (1.0, 1.0) } else { (0.0, 0.0) };
        let opt_z = func.eval_z(opt_coord.0, opt_coord.1);
        let opt_p = project_pixel(opt_coord.0, opt_coord.1, opt_z);
        text_markers.push((opt_p[0], opt_p[1], "★", Color::Yellow));

        let buf = frame.buffer_mut();
        rast.blit_to_ratatui(inner_area, buf);

        for (px, py, sym, col) in text_markers {
            if px < 0.0 || py < 0.0 { continue; }
            let col_idx = inner_area.left() + (px.round() as u16);
            let row_idx = inner_area.top() + ((py / 2.0).round() as u16);
            if col_idx < inner_area.right() && row_idx < inner_area.bottom() {
                let cell = &mut buf[(col_idx, row_idx)];
                cell.set_symbol(sym);
                cell.set_style(Style::default().fg(col).add_modifier(Modifier::BOLD));
            }
        }
    }

    // 3. GRAFIK KONVERGENSI BRAILLE
    fn draw_convergence_chart(&self, frame: &mut Frame, area: Rect) {
        if let Some(res) = &self.result {
            let mut datasets = Vec::new();
            let top_colors = [Color::Green, Color::Cyan, Color::Yellow, Color::Magenta, Color::Blue];

            for (i, cand) in res.candidates.iter().take(5).enumerate() {
                datasets.push(
                    Dataset::default()
                        .name(format!("#{} (f={:.1e})", i + 1, cand.best_f))
                        .marker(symbols::Marker::Braille)
                        .graph_type(GraphType::Line)
                        .style(Style::default().fg(top_colors[i % top_colors.len()]))
                        .data(&cand.convergence_curve),
                );
            }

            let max_x = self.max_iterations as f64;
            let chart = Chart::new(datasets)
                .block(Block::default().title(" Grafik Konvergensi: log10(f(x)) vs Iterasi ").borders(Borders::ALL))
                .x_axis(
                    Axis::default()
                        .title("Iterasi")
                        .style(Style::default().fg(Color::Gray))
                        .bounds([0.0, max_x])
                        .labels(vec![Span::raw("0"), Span::raw(format!("{:.0}", max_x / 2.0)), Span::raw(format!("{:.0}", max_x))]),
                )
                .y_axis(
                    Axis::default()
                        .title("log10(f)")
                        .style(Style::default().fg(Color::Gray))
                        .bounds([-16.0, 6.0])
                        .labels(vec![Span::raw("-16 (1e-16)"), Span::raw("-8 (1e-8)"), Span::raw("0 (1.0)"), Span::raw("6 (1e6)")]),
                );

            frame.render_widget(chart, area);
        }
    }

    // 4. LEADERBOARD TABLE
    fn draw_leaderboard_table(&self, frame: &mut Frame, area: Rect) {
        if let Some(res) = &self.result {
            let header = Row::new(vec![
                Cell::from("Rank").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Cell::from("Nilai f(x) Terbaik").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Cell::from("Iterasi").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Cell::from("Vektor Koordinat x (5 Dimensi Pertama)").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            ])
            .bottom_margin(1);

            let rows = res.candidates.iter().take(10).enumerate().map(|(i, c)| {
                let coords_str = c
                    .best_point
                    .iter()
                    .take(5)
                    .map(|v| format!("{:.3}", v))
                    .collect::<Vec<_>>()
                    .join(", ");

                let color = if i == 0 { Color::Green } else { Color::White };
                Row::new(vec![
                    Cell::from(format!("#{}", i + 1)).style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
                    Cell::from(format!("{:.6e}", c.best_f)).style(Style::default().fg(color)),
                    Cell::from(format!("{}", c.iterations)),
                    Cell::from(format!("[{} ...]", coords_str)),
                ])
            });

            let table = Table::new(
                rows,
                [
                    Constraint::Length(8),
                    Constraint::Length(24),
                    Constraint::Length(12),
                    Constraint::Min(30),
                ],
            )
            .header(header)
            .block(Block::default().title(" Leaderboard 10 Kandidat Terbaik ").borders(Borders::ALL));

            frame.render_widget(table, area);
        }
    }

    // 5. PERFORMA & SYSTEM STATS
    fn draw_system_stats(&self, frame: &mut Frame, area: Rect) {
        if let Some(res) = &self.result {
            let iter_label = match res.algorithm {
                OptimizationAlgorithm::NelderMead => "  • Total Iterasi Simplex:",
                OptimizationAlgorithm::ConjugateGradient => "  • Total Iterasi CG:     ",
            };
            let lines = vec![
                TuiLine::from(vec![
                    Span::styled("Spesifikasi Eksekusi Komputasi Native:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(""),
                TuiLine::from(vec![
                    Span::raw("  • Algoritma Aktif:      "),
                    Span::styled(res.algorithm.name(), Style::default().fg(Color::LightGreen).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(vec![
                    Span::raw("  • Multithreading Engine: "),
                    Span::styled("Rayon Work-Stealing Pool", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(vec![
                    Span::raw("  • Thread CPU Aktif:     "),
                    Span::styled(format!("{} Threads", res.cpu_threads), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(vec![
                    Span::raw("  • Throughput Komputasi: "),
                    Span::styled(format!("{:.0} kandidat / detik", res.throughput), Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(vec![
                    Span::raw("  • Waktu Komputasi:      "),
                    Span::styled(format!("{:.3} milidetik ({:.4} detik)", res.elapsed_ms, res.elapsed_ms / 1000.0), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                ]),
                TuiLine::from(vec![
                    Span::raw(iter_label),
                    Span::styled(format!("{} iterasi", res.total_evaluations), Style::default().fg(Color::White)),
                ]),
                TuiLine::from(vec![
                    Span::raw("  • Memori Heap:          "),
                    Span::styled("Zero-allocation per inner iteration loop", Style::default().fg(Color::Cyan)),
                ]),
                TuiLine::from(""),
                TuiLine::from(vec![
                    Span::styled("Status Optimasi: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    if res.global_best_f < 1e-4 {
                        Span::styled("GLOBAL MINIMUM DITEMUKAN! ★", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))
                    } else {
                        Span::styled("Konvergen ke Cekungan Terdekat", Style::default().fg(Color::Yellow))
                    },
                ]),
            ];

            let p = Paragraph::new(lines)
                .block(Block::default().title(" Rincian Hardware & Performa ").borders(Borders::ALL));
            frame.render_widget(p, area);
        }
    }

    fn draw_status_bar(&self, frame: &mut Frame, area: Rect) {
        let speed_ratio = 75.0 / (self.anim_delay_ms as f64);
        let status_text = if let Some(res) = &self.result {
            vec![
                Span::raw(" STATUS: "),
                Span::styled(if self.is_playing { "ANIMASI (PLAY)" } else { "JEDA (PAUSE)" }, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(" | Step: "),
                Span::styled(format!("{}/{}", self.anim_step, res.max_steps), Style::default().fg(Color::Yellow)),
                Span::raw(" | Speed: "),
                Span::styled(format!("{:.1}x", speed_ratio), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(" | Global Best: "),
                Span::styled(format!("{:.4e}", res.global_best_f), Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            ]
        } else {
            vec![Span::raw(" STATUS: Siap")]
        };

        let bar = Paragraph::new(TuiLine::from(status_text))
            .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(Color::DarkGray)));
        frame.render_widget(bar, area);
    }

    // DIALOG MODAL INPUT MANUAL (Dimensi & Kandidat)
    fn draw_input_modal(&self, frame: &mut Frame, area: Rect) {
        if let InputPrompt::None = self.input_prompt {
            return;
        }

        let (title, prompt_val, helper) = match &self.input_prompt {
            InputPrompt::Dimension(val) => (
                " Input Manual Jumlah Dimensi (D) ",
                val.as_str(),
                "Ketik angka (2 s/d 100), tekan Enter untuk konfirmasi, Esc untuk batal",
            ),
            InputPrompt::Candidates(val) => (
                " Input Manual Jumlah Kandidat (K) ",
                val.as_str(),
                "Ketik angka (1 s/d 50.000), tekan Enter untuk konfirmasi, Esc untuk batal",
            ),
            InputPrompt::None => unreachable!(),
        };

        let modal_area = Rect {
            x: area.left() + (area.width.saturating_sub(68)) / 2,
            y: area.top() + (area.height.saturating_sub(7)) / 2,
            width: 68.min(area.width),
            height: 7.min(area.height),
        };

        let block = Block::default()
            .title(Span::styled(title, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));

        let lines = vec![
            TuiLine::from(""),
            TuiLine::from(vec![
                Span::raw(" Nilai: [ "),
                Span::styled(
                    if prompt_val.is_empty() { "_" } else { prompt_val },
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                ),
                Span::styled("▌", Style::default().fg(Color::Yellow)),
                Span::raw(" ]"),
            ]),
            TuiLine::from(Span::styled(format!(" {}", helper), Style::default().fg(Color::DarkGray))),
        ];

        let p = Paragraph::new(lines).block(block);
        frame.render_widget(p, modal_area);
    }
}
