// main.rs - Entry point for Ratatui TUI with 2D/3D Zoom & Pan, Speed Control, & Manual Inputs
mod app;
mod optimizer;

use app::{InputPrompt, TuiApp};
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::stdout;
use std::time::{Duration, Instant};
use crate::optimizer::ObjectiveFunction;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Setup panic hook untuk restore terminal & mouse capture jika panic
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture);
        original_hook(panic_info);
    }));

    // 2. Inisialisasi terminal dengan Mouse Capture aktif
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = TuiApp::default();
    let mut last_tick = Instant::now();

    // State interaksi mouse
    let mut is_mouse_dragging = false;
    let mut drag_col: u16 = 0;
    let mut drag_row: u16 = 0;

    loop {
        terminal.draw(|f| app.draw(f))?;

        if app.should_quit {
            break;
        }

        // Kecepatan animasi dinamis sesuai anim_delay_ms
        let tick_rate = Duration::from_millis(app.anim_delay_ms);
        if last_tick.elapsed() >= tick_rate {
            app.tick();
            last_tick = Instant::now();
        }

        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_millis(0));

        if event::poll(timeout)? {
            match event::read()? {
                // ================= INTERAKSI MOUSE =================
                Event::Mouse(mouse) => {
                    let term_width = terminal.size()?.width as f64;
                    let term_height = terminal.size()?.height as f64;

                    // Hitung fraksi kursor mouse di dalam area visualisasi kanan
                    // (Area visualisasi kanan berada di x > 36)
                    let visual_left = 36.0f64;
                    let visual_width = (term_width - visual_left - 2.0).max(10.0);
                    let visual_top = 4.0f64;
                    let visual_height = (term_height - visual_top - 4.0).max(10.0);

                    let frac_x = ((mouse.column as f64 - visual_left) / visual_width).clamp(0.0, 1.0);
                    let frac_y = ((mouse.row as f64 - visual_top) / visual_height).clamp(0.0, 1.0);

                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            is_mouse_dragging = true;
                            drag_col = mouse.column;
                            drag_row = mouse.row;
                        }
                        MouseEventKind::Drag(MouseButton::Left) => {
                            if is_mouse_dragging {
                                let dx = mouse.column as i32 - drag_col as i32;
                                let dy = mouse.row as i32 - drag_row as i32;

                                if app.selected_tab == 0 {
                                    // 2. GESER MANUAL PETA KONTUR 2D (PANNING)
                                    let d_frac_x = (dx as f64) / visual_width;
                                    let d_frac_y = (dy as f64) / visual_height;
                                    app.pan_2d(d_frac_x, d_frac_y);
                                } else if app.selected_tab == 1 {
                                    // ROTASI 3D BEBAS
                                    app.yaw_3d += (dx as f64) * 0.04;
                                    app.pitch_3d = (app.pitch_3d - (dy as f64) * 0.03).clamp(0.1, 1.55);
                                }

                                drag_col = mouse.column;
                                drag_row = mouse.row;
                            }
                        }
                        MouseEventKind::Up(MouseButton::Left) => {
                            is_mouse_dragging = false;
                        }
                        MouseEventKind::ScrollDown => {
                            if app.selected_tab == 0 {
                                // 2. ZOOM OUT 2D BERPUSAT PADA KURSOR MOUSE PENGGUNA
                                app.zoom_2d_at(1.18, (frac_x, frac_y));
                            } else if app.selected_tab == 1 {
                                // ZOOM OUT 3D
                                app.zoom_3d = (app.zoom_3d * 0.92).max(0.4);
                            }
                        }
                        MouseEventKind::ScrollUp => {
                            if app.selected_tab == 0 {
                                // 2. ZOOM IN 2D BERPUSAT PADA KURSOR MOUSE PENGGUNA
                                app.zoom_2d_at(0.82, (frac_x, frac_y));
                            } else if app.selected_tab == 1 {
                                // ZOOM IN 3D
                                app.zoom_3d = (app.zoom_3d * 1.08).min(3.0);
                            }
                        }
                        _ => {}
                    }
                }

                // ================= KEYBOARD INPUT =================
                Event::Key(key) => {
                    if key.kind == KeyEventKind::Press {
                        // 4. JIKA SEDANG DIALOG MODAL INPUT MANUAL (Dimensi / Kandidat)
                        if let InputPrompt::Dimension(mut val) = app.input_prompt.clone() {
                            match key.code {
                                KeyCode::Char(c) if c.is_ascii_digit() && val.len() < 4 => {
                                    val.push(c);
                                    app.input_prompt = InputPrompt::Dimension(val);
                                }
                                KeyCode::Backspace => {
                                    val.pop();
                                    app.input_prompt = InputPrompt::Dimension(val);
                                }
                                KeyCode::Enter => {
                                    if let Ok(d) = val.parse::<usize>() {
                                        app.dimension = d.clamp(2, 100);
                                        app.run_simulation();
                                    }
                                    app.input_prompt = InputPrompt::None;
                                }
                                KeyCode::Esc => {
                                    app.input_prompt = InputPrompt::None;
                                }
                                _ => {}
                            }
                            continue;
                        }

                        if let InputPrompt::Candidates(mut val) = app.input_prompt.clone() {
                            match key.code {
                                KeyCode::Char(c) if c.is_ascii_digit() && val.len() < 6 => {
                                    val.push(c);
                                    app.input_prompt = InputPrompt::Candidates(val);
                                }
                                KeyCode::Backspace => {
                                    val.pop();
                                    app.input_prompt = InputPrompt::Candidates(val);
                                }
                                KeyCode::Enter => {
                                    if let Ok(k) = val.parse::<usize>() {
                                        app.num_candidates = k.clamp(1, 50000);
                                        app.run_simulation();
                                    }
                                    app.input_prompt = InputPrompt::None;
                                }
                                KeyCode::Esc => {
                                    app.input_prompt = InputPrompt::None;
                                }
                                _ => {}
                            }
                            continue;
                        }

                        // MODE NORMAL
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => {
                                app.should_quit = true;
                            }
                            KeyCode::Char(' ') => {
                                app.is_playing = !app.is_playing;
                            }
                            // 3. KONTROL SPEED ANIMASI
                            KeyCode::Char('>') | KeyCode::Char('.') => {
                                app.speed_up();
                            }
                            KeyCode::Char('<') | KeyCode::Char(',') => {
                                app.slow_down();
                            }
                            KeyCode::Char('l') => {
                                app.is_playing = false;
                                app.tick();
                            }
                            KeyCode::Char('r') => {
                                app.anim_step = 0;
                                app.reset_2d_camera();
                            }
                            KeyCode::Char('o') => {
                                app.auto_orbit_3d = !app.auto_orbit_3d;
                            }
                            KeyCode::Char('m') => {
                                app.multi_start_visual = !app.multi_start_visual;
                            }
                            KeyCode::Tab => {
                                app.selected_tab = (app.selected_tab + 1) % 5;
                            }
                            KeyCode::Char('1') => app.selected_tab = 0,
                            KeyCode::Char('2') => app.selected_tab = 1,
                            KeyCode::Char('3') => app.selected_tab = 2,
                            KeyCode::Char('4') => app.selected_tab = 3,
                            KeyCode::Char('5') => app.selected_tab = 4,

                            // 4. INPUT MANUAL KETIK DIMENSI (D) & KANDIDAT (K)
                            KeyCode::Char('d') | KeyCode::Char('D') => {
                                app.input_prompt = InputPrompt::Dimension(String::new());
                            }
                            KeyCode::Char('k') | KeyCode::Char('K') => {
                                app.input_prompt = InputPrompt::Candidates(String::new());
                            }

                            // 4. PENAMBAHAN & PENGURANGAN BERTAMBAH 1 PER SATU
                            KeyCode::Char('+') | KeyCode::Char('=') => {
                                if app.dimension < 100 {
                                    app.dimension += 1;
                                    app.run_simulation();
                                }
                            }
                            KeyCode::Char('-') | KeyCode::Char('_') => {
                                if app.dimension > 2 {
                                    app.dimension -= 1;
                                    app.run_simulation();
                                }
                            }
                            KeyCode::Char(']') => {
                                if app.num_candidates < 50000 {
                                    app.num_candidates += 1;
                                    app.run_simulation();
                                }
                            }
                            KeyCode::Char('[') => {
                                if app.num_candidates > 1 {
                                    app.num_candidates -= 1;
                                    app.run_simulation();
                                }
                            }

                            KeyCode::Char('f') => {
                                app.selected_func = match app.selected_func {
                                    ObjectiveFunction::Rosenbrock => ObjectiveFunction::Sphere,
                                    ObjectiveFunction::Sphere => ObjectiveFunction::Rastrigin,
                                    ObjectiveFunction::Rastrigin => ObjectiveFunction::Ackley,
                                    ObjectiveFunction::Ackley => ObjectiveFunction::Rosenbrock,
                                };
                                app.run_simulation();
                            }

                            // Panah 3D alternatif
                            KeyCode::Left => app.yaw_3d -= 0.15,
                            KeyCode::Right => app.yaw_3d += 0.15,
                            KeyCode::Up => app.pitch_3d = (app.pitch_3d + 0.1).min(1.5),
                            KeyCode::Down => app.pitch_3d = (app.pitch_3d - 0.1).max(0.1),

                            KeyCode::Char('a') => {
                                app.use_adaptive_params = !app.use_adaptive_params;
                                app.run_simulation();
                            }
                            KeyCode::Char('g') | KeyCode::Char('G') | KeyCode::Char('c') | KeyCode::Char('C') => {
                                app.selected_algorithm = app.selected_algorithm.toggle();
                                app.run_simulation();
                            }
                            _ => {}
                        }
                    }
                }

                _ => {}
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;

    Ok(())
}
