#[cfg(target_os = "android")]
mod android;
pub mod engine;

use std::path::PathBuf;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, TextFormat, UiBuilder, Vec2, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use engine::{Calculator, Const, Func, Key, Memory, Op, Postfix, Span, Style, format_number, plain, span};

const DIGIT: Color32 = Color32::from_rgb(0x33, 0x33, 0x35);
const EDIT: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x61);
const OPERATOR: Color32 = Color32::from_rgb(0xFF, 0x95, 0x00);
const SCIENTIFIC: Color32 = Color32::from_rgb(0x20, 0x20, 0x22);
const PANEL: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
const MUTED: Color32 = Color32::from_rgb(0x98, 0x98, 0x9E);

#[derive(Clone, Copy)]
enum Face {
    /// Text with a style mark before each piece: ^ raised, _ lowered, / italic, | normal.
    Text(&'static str),
    Backspace,
    /// A root sign over x with this index.
    Root(&'static str),
}

/// What a key shows, its name for screen readers, and what it does.
type Slot = (Face, &'static str, Key);

const BASIC: [[Slot; 4]; 5] = {
    use Face::{Backspace, Text};
    [
        [
            (Backspace, "Backspace", Key::Backspace),
            (Text("|AC"), "Clear", Key::Clear),
            (Text("|%"), "%", Key::Postfix(Postfix::Percent)),
            (Text("|÷"), "÷", Key::Op(Op::Div)),
        ],
        [
            (Text("|7"), "7", Key::Digit(7)),
            (Text("|8"), "8", Key::Digit(8)),
            (Text("|9"), "9", Key::Digit(9)),
            (Text("|×"), "×", Key::Op(Op::Mul)),
        ],
        [
            (Text("|4"), "4", Key::Digit(4)),
            (Text("|5"), "5", Key::Digit(5)),
            (Text("|6"), "6", Key::Digit(6)),
            (Text("|−"), "−", Key::Op(Op::Sub)),
        ],
        [
            (Text("|1"), "1", Key::Digit(1)),
            (Text("|2"), "2", Key::Digit(2)),
            (Text("|3"), "3", Key::Digit(3)),
            (Text("|+"), "+", Key::Op(Op::Add)),
        ],
        [
            (Text("^+|/_−"), "±", Key::Negate),
            (Text("|0"), "0", Key::Digit(0)),
            (Text("|."), ".", Key::Dot),
            (Text("|="), "=", Key::Equals),
        ],
    ]
};

/// The scientific keys. `None` is the "2nd" key.
const EXTRA: [[Option<Slot>; 6]; 5] = {
    use Face::{Root, Text};
    [
        [
            Some((Text("|("), "(", Key::Open)),
            Some((Text("|)"), ")", Key::Close)),
            Some((Text("|mc"), "mc", Key::Memory(Memory::Clear))),
            Some((Text("|m+"), "m+", Key::Memory(Memory::Add))),
            Some((Text("|m−"), "m−", Key::Memory(Memory::Subtract))),
            Some((Text("|mr"), "mr", Key::Memory(Memory::Recall))),
        ],
        [
            None,
            Some((Text("|x^2"), "x squared", Key::Postfix(Postfix::Square))),
            Some((Text("|x^3"), "x cubed", Key::Postfix(Postfix::Cube))),
            Some((Text("|x^y"), "x to the y", Key::Op(Op::Pow))),
            Some((Text("/e^x"), "e to the x", Key::ExpE)),
            Some((Text("|10^x"), "10 to the x", Key::Exp10)),
        ],
        [
            Some((Text("^1|/_x"), "1 over x", Key::Postfix(Postfix::Inverse))),
            Some((Root("2"), "square root", Key::Func(Func::Sqrt))),
            Some((Root("3"), "cube root", Key::Func(Func::Cbrt))),
            Some((Root("y"), "y root", Key::Op(Op::Root))),
            Some((Text("|ln"), "ln", Key::Func(Func::Ln))),
            Some((Text("|log_10"), "log 10", Key::Func(Func::Log10))),
        ],
        [
            Some((Text("|x!"), "x!", Key::Postfix(Postfix::Factorial))),
            Some((Text("|sin"), "sin", Key::Func(Func::Sin))),
            Some((Text("|cos"), "cos", Key::Func(Func::Cos))),
            Some((Text("|tan"), "tan", Key::Func(Func::Tan))),
            Some((Text("/e"), "e", Key::Const(Const::E))),
            Some((Text("|EE"), "EE", Key::Exponent)),
        ],
        [
            Some((Text("|Rand"), "Rand", Key::Random)),
            Some((Text("|sinh"), "sinh", Key::Func(Func::Sinh))),
            Some((Text("|cosh"), "cosh", Key::Func(Func::Cosh))),
            Some((Text("|tanh"), "tanh", Key::Func(Func::Tanh))),
            Some((Text("|π"), "π", Key::Const(Const::Pi))),
            Some((Text("|Rad"), "Angle unit", Key::Angle)),
        ],
    ]
};

/// What a scientific key becomes while "2nd" is on.
fn second(slot: Slot) -> Slot {
    use Face::Text;
    match slot.2 {
        Key::Func(Func::Sin) => (Text("|sin^−1"), "inverse sin", Key::Func(Func::Asin)),
        Key::Func(Func::Cos) => (Text("|cos^−1"), "inverse cos", Key::Func(Func::Acos)),
        Key::Func(Func::Tan) => (Text("|tan^−1"), "inverse tan", Key::Func(Func::Atan)),
        Key::Func(Func::Sinh) => (Text("|sinh^−1"), "inverse sinh", Key::Func(Func::Asinh)),
        Key::Func(Func::Cosh) => (Text("|cosh^−1"), "inverse cosh", Key::Func(Func::Acosh)),
        Key::Func(Func::Tanh) => (Text("|tanh^−1"), "inverse tanh", Key::Func(Func::Atanh)),
        Key::Func(Func::Log10) => (Text("|log_2"), "log 2", Key::Func(Func::Log2)),
        Key::Exp10 => (Text("|2^x"), "2 to the x", Key::Exp2),
        _ => slot,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Nothing,
    Menu,
    History,
}

pub struct CalculatorApp {
    calc: Calculator,
    scientific: bool,
    second: bool,
    open: Open,
    /// Where the history and settings are saved, if anywhere.
    dir: Option<PathBuf>,
    #[cfg(target_os = "android")]
    android: Option<winit::platform::android::activity::AndroidApp>,
}

impl CalculatorApp {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let read = |name| {
            dir.as_ref()
                .and_then(|d| std::fs::read_to_string(d.join(name)).ok())
                .unwrap_or_default()
        };
        let settings = read("settings");
        let mut calc = Calculator::default();
        calc.radians = settings.contains("radians");
        calc.history = engine::parse_history(&read("history"));
        Self {
            calc,
            scientific: settings.contains("scientific"),
            second: false,
            open: Open::Nothing,
            dir,
            #[cfg(target_os = "android")]
            android: None,
        }
    }

    fn save(&self, name: &str, text: &str) {
        // Losing a setting is not worth interrupting anyone for.
        if let Some(dir) = &self.dir {
            let _ = std::fs::write(dir.join(name), text);
        }
    }

    fn save_settings(&self) {
        let mode = if self.scientific { "scientific" } else { "basic" };
        let angle = if self.calc.radians { "radians" } else { "degrees" };
        self.save("settings", &format!("{mode} {angle}"));
    }

    fn save_history(&self) {
        self.save("history", &engine::write_history(&self.calc.history));
    }

    fn press(&mut self, key: Key) {
        self.calc.press(key);
        match key {
            Key::Equals => self.save_history(),
            Key::Angle => self.save_settings(),
            _ => {}
        }
    }

    /// The part of the screen not covered by the status and navigation bars.
    #[cfg(target_os = "android")]
    fn safe_area(&self, ui: &egui::Ui) -> Rect {
        let full = ui.max_rect();
        let Some(app) = &self.android else { return full };
        let (top, bottom) = android::system_bars(app).unwrap_or_else(|e| {
            log::warn!("could not read the system bar sizes: {e}");
            (0, 0)
        });
        if top == 0 && ui.input(|i| i.time) < 3.0 {
            // Not known until the window is attached, so look again shortly.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        let scale = ui.ctx().pixels_per_point();
        let mut safe = full;
        safe.min.y += top as f32 / scale;
        safe.max.y -= bottom as f32 / scale;
        safe
    }

    #[cfg(not(target_os = "android"))]
    fn safe_area(&self, ui: &egui::Ui) -> Rect {
        ui.max_rect()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);
        let safe = self.safe_area(ui);
        let unit = safe.width();
        let area = Rect::from_min_max(
            pos2(safe.left() + unit * 0.06, safe.top() + 12.0),
            pos2(
                safe.right() - unit * 0.06,
                safe.bottom() - (safe.height() * 0.035).max(10.0),
            ),
        );
        let was_open = self.open;

        let size = Vec2::splat(40.0);
        let history = Rect::from_min_size(area.min, size);
        if round_button(ui, history, "History").clicked() {
            self.open = if was_open == Open::History {
                Open::Nothing
            } else {
                Open::History
            };
        }
        clock_icon(ui, history.center());
        let mode = Rect::from_min_size(pos2(area.right() - size.x, area.top()), size);
        if round_button(ui, mode, "Mode").clicked() {
            self.open = if was_open == Open::Menu {
                Open::Nothing
            } else {
                Open::Menu
            };
        }
        calculator_icon(ui, mode.center());

        let top = self.keypad(ui, area, was_open == Open::Nothing);
        if was_open == Open::Menu {
            self.menu(ui, mode, area);
        }
        self.readout(ui, area, top);
    }

    /// Draws the keys, or the history in their place, and returns their top edge.
    fn keypad(&mut self, ui: &mut egui::Ui, area: Rect, enabled: bool) -> f32 {
        let gap = area.width() * 0.021;
        let width = (area.width() - 3.0 * gap) / 4.0;
        let round = ((area.height() * 0.66 - 4.0 * gap) / 5.0).min(width);
        let flat = ((area.height() * 0.74 - 9.0 * gap) / 10.0).min(width * 0.6);
        let height = if self.scientific { flat } else { round };
        let rows = if self.scientific { 10.0 } else { 5.0 };
        let top = area.bottom() - rows * height - (rows - 1.0) * gap;
        if self.open == Open::History {
            self.history(ui, Rect::from_min_max(pos2(area.left(), top), area.max));
            return top;
        }

        let mut pressed = None;
        let mut y = top;
        if self.scientific {
            let width = (area.width() - 5.0 * gap) / 6.0;
            for row in EXTRA {
                for (c, slot) in row.into_iter().enumerate() {
                    let rect =
                        Rect::from_min_size(pos2(area.left() + c as f32 * (width + gap), y), vec2(width, height));
                    let Some(slot) = slot else {
                        let face = Face::Text("|2^nd");
                        if key(ui, rect, face, "2nd", SCIENTIFIC, height * 0.4, self.second, enabled) {
                            self.second = !self.second;
                        }
                        continue;
                    };
                    let (mut face, name, action) = if self.second { second(slot) } else { slot };
                    if action == Key::Angle && self.calc.radians {
                        face = Face::Text("|Deg");
                    }
                    let lit = action == Key::Memory(Memory::Recall) && self.calc.has_memory();
                    if key(ui, rect, face, name, SCIENTIFIC, height * 0.4, lit, enabled) {
                        pressed = Some(action);
                    }
                }
                y += height + gap;
            }
        }
        for row in BASIC {
            for (c, (mut face, name, action)) in row.into_iter().enumerate() {
                let rect = Rect::from_min_size(pos2(area.left() + c as f32 * (width + gap), y), vec2(width, height));
                if action == Key::Clear && self.calc.is_typing() {
                    face = Face::Text("|C");
                }
                let (fill, size) = match action {
                    Key::Op(_) | Key::Equals => (OPERATOR, 0.54),
                    Key::Clear | Key::Backspace | Key::Postfix(_) => (EDIT, 0.4),
                    _ => (DIGIT, 0.44),
                };
                if key(ui, rect, face, name, fill, height * size, false, enabled) {
                    pressed = Some(action);
                }
            }
            y += height + gap;
        }
        if let Some(action) = pressed {
            self.press(action);
        }
        top
    }

    fn readout(&self, ui: &egui::Ui, area: Rect, keys_top: f32) {
        let width = area.width() - 8.0;
        let size = if self.scientific { 48.0 } else { 68.0 };
        let base = pos2(area.right() - 4.0, keys_top - 8.0);
        let height = line(ui, base, &self.calc.display(), size, Color32::WHITE, width);
        line(
            ui,
            base - vec2(0.0, height),
            &self.calc.expression(),
            26.0,
            MUTED,
            width,
        );
        if self.scientific && self.calc.radians {
            let at = area.min + vec2(52.0, 20.0);
            ui.painter()
                .text(at, Align2::LEFT_CENTER, "Rad", FontId::proportional(15.0), MUTED);
        }
    }

    fn menu(&mut self, ui: &egui::Ui, below: Rect, area: Rect) {
        // A tap anywhere else closes the menu.
        let outside = Rect::from_min_max(pos2(ui.max_rect().left(), below.bottom()), ui.max_rect().max);
        if ui
            .interact(outside, ui.scope_id().with("outside"), Sense::click())
            .clicked()
        {
            self.open = Open::Nothing;
        }
        let row = vec2(190.0, 50.0);
        let menu = Rect::from_min_size(
            pos2(area.right() - row.x, below.bottom() + 8.0),
            vec2(row.x, row.y * 2.0),
        );
        ui.painter()
            .rect_filled(menu, 16.0, Color32::from_rgb(0x2C, 0x2C, 0x2E));
        for (i, (name, scientific)) in [("Basic", false), ("Scientific", true)].into_iter().enumerate() {
            let rect = Rect::from_min_size(menu.min + vec2(0.0, i as f32 * row.y), row);
            let response = hit(ui, rect, name, true);
            if response.is_pointer_button_down_on() {
                ui.painter().rect_filled(rect, 16.0, Color32::from_white_alpha(20));
            }
            let at = rect.left_center() + vec2(44.0, 0.0);
            ui.painter().text(
                at,
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(18.0),
                Color32::WHITE,
            );
            if self.scientific == scientific {
                let c = rect.left_center() + vec2(24.0, 0.0);
                let tick = [vec2(-6.0, 0.0), vec2(-2.0, 5.0), vec2(6.0, -5.0)].map(|d| c + d);
                ui.painter().add(Shape::line(tick.to_vec(), Stroke::new(2.0, OPERATOR)));
            }
            if response.clicked() {
                self.scientific = scientific;
                self.open = Open::Nothing;
                self.save_settings();
            }
        }
        ui.painter().hline(
            menu.x_range().shrink(12.0),
            menu.center().y,
            Stroke::new(1.0, Color32::from_gray(70)),
        );
    }

    fn history(&mut self, ui: &mut egui::Ui, panel: Rect) {
        ui.painter().rect_filled(panel, 24.0, PANEL);
        let inner = panel.shrink2(vec2(18.0, 10.0));
        let font = FontId::proportional(18.0);
        let head = |x: f32| pos2(x, inner.top() + 20.0);
        ui.painter().text(
            head(inner.center().x),
            Align2::CENTER_CENTER,
            "History",
            font.clone(),
            Color32::WHITE,
        );
        let button = vec2(64.0, 40.0);
        let done = Rect::from_min_size(pos2(inner.right() - button.x, inner.top()), button);
        ui.painter().text(
            head(inner.right()),
            Align2::RIGHT_CENTER,
            "Done",
            font.clone(),
            OPERATOR,
        );
        if hit(ui, done, "Done", true).clicked() {
            self.open = Open::Nothing;
        }
        if self.calc.history.is_empty() {
            ui.painter()
                .text(inner.center(), Align2::CENTER_CENTER, "No history yet", font, MUTED);
            return;
        }
        ui.painter()
            .text(head(inner.left()), Align2::LEFT_CENTER, "Clear", font, OPERATOR);
        if hit(ui, Rect::from_min_size(inner.min, button), "Clear history", true).clicked() {
            self.calc.history.clear();
            self.save_history();
            return;
        }
        let list = Rect::from_min_max(pos2(inner.left(), inner.top() + 44.0), inner.max);
        let mut chosen = None;
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for entry in self.calc.history.iter().rev() {
                    let (rect, response) = ui.allocate_exact_size(vec2(list.width(), 66.0), Sense::click());
                    let result = format_number(entry.value);
                    let name = format!("{} = {result}", plain(&entry.expression));
                    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                    if response.is_pointer_button_down_on() {
                        ui.painter().rect_filled(rect, 10.0, Color32::from_white_alpha(14));
                    }
                    let right = pos2(rect.right() - 6.0, rect.bottom() - 6.0);
                    let width = rect.width() - 12.0;
                    line(ui, right - vec2(0.0, 28.0), &entry.expression, 17.0, MUTED, width);
                    line(ui, right, &[span(result, Style::Normal)], 24.0, Color32::WHITE, width);
                    ui.painter()
                        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, Color32::from_gray(52)));
                    if response.clicked() {
                        chosen = Some(entry.value);
                    }
                }
            });
        });
        if let Some(value) = chosen {
            self.calc.recall(value);
            self.open = Open::Nothing;
        }
    }
}

/// A clickable area with a name for screen readers.
fn hit(ui: &egui::Ui, rect: Rect, name: &str, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(name), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    response
}

/// Draws a key and says whether it was tapped.
#[allow(clippy::too_many_arguments)]
fn key(ui: &egui::Ui, rect: Rect, face: Face, name: &str, fill: Color32, size: f32, lit: bool, enabled: bool) -> bool {
    let response = hit(ui, rect, name, enabled);
    let (fill, ink) = if lit {
        (Color32::from_gray(0xD4), Color32::BLACK)
    } else {
        (fill, Color32::WHITE)
    };
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        fill.lerp_to_gamma(Color32::WHITE, 0.35)
    } else {
        fill
    };
    let radius = CornerRadius::same((rect.height() / 2.0).min(255.0) as u8);
    let rim = Stroke::new(1.0, Color32::from_white_alpha(16));
    ui.painter().rect(rect, radius, fill, rim, StrokeKind::Inside);
    match face {
        Face::Text(marked) => {
            let galley = layout(ui, &unmark(marked), size, ink);
            // Shrink long labels such as "sinh⁻¹" to fit narrow keys.
            let max = rect.width() * 0.84;
            let galley = if galley.size().x > max {
                layout(ui, &unmark(marked), size * max / galley.size().x, ink)
            } else {
                galley
            };
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
        }
        Face::Backspace => backspace_icon(ui, rect.center(), size * 0.8, ink),
        Face::Root(index) => root_icon(ui, rect.center(), index, size, ink),
    }
    response.clicked()
}

fn unmark(marked: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut chars = marked.chars().peekable();
    while let Some(c) = chars.next() {
        let style = match c {
            '^' => Style::Super,
            '_' => Style::Sub,
            '|' => Style::Normal,
            // A slash is a mark only at the start; elsewhere it is a fraction bar.
            '/' if spans.is_empty() => Style::Italic,
            c => {
                if let Some(last) = spans.last_mut() {
                    last.text.push(c);
                }
                continue;
            }
        };
        spans.push(span("", style));
        if style != Style::Italic && chars.peek() == Some(&'/') {
            spans.last_mut().expect("just added").text.push('/');
            chars.next();
        }
    }
    spans
}

fn layout(ui: &egui::Ui, spans: &[Span], size: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for s in spans {
        let small = matches!(s.style, Style::Super | Style::Sub);
        let ghost = s.style == Style::Ghost;
        let format = TextFormat {
            font_id: FontId::proportional(if small { size * 0.6 } else { size }),
            color: if ghost { color.gamma_multiply(0.4) } else { color },
            italics: s.style == Style::Italic,
            valign: if s.style == Style::Super {
                Align::TOP
            } else {
                Align::BOTTOM
            },
            ..Default::default()
        };
        job.append(&s.text, 0.0, format);
    }
    ui.painter().layout_job(job)
}

/// Draws right-aligned text ending at `pos` and returns its height.
/// Long text shrinks, then loses its start.
fn line(ui: &egui::Ui, pos: Pos2, spans: &[Span], size: f32, color: Color32, max_width: f32) -> f32 {
    let mut galley = layout(ui, spans, size, color);
    if galley.size().x > max_width {
        let size = (size * max_width / galley.size().x * 0.98).max(size * 0.5);
        let mut rest = spans.to_vec();
        galley = layout(ui, &rest, size, color);
        while galley.size().x > max_width && !rest.is_empty() {
            if rest[0].text.chars().nth(1).is_some() {
                rest[0].text.remove(0);
            } else {
                rest.remove(0);
            }
            let shown: Vec<Span> = [span("…", Style::Normal)]
                .into_iter()
                .chain(rest.iter().cloned())
                .collect();
            galley = layout(ui, &shown, size, color);
        }
    }
    let height = galley.size().y;
    let rect = Align2::RIGHT_BOTTOM.anchor_size(pos, galley.size());
    ui.painter().galley(rect.min, galley, color);
    height
}

fn round_button(ui: &egui::Ui, rect: Rect, name: &str) -> Response {
    let response = hit(ui, rect, name, true);
    let fill = if response.is_pointer_button_down_on() {
        EDIT
    } else {
        PANEL
    };
    ui.painter().circle(
        rect.center(),
        rect.width() / 2.0,
        fill,
        Stroke::new(1.0, Color32::from_white_alpha(20)),
    );
    response
}

fn clock_icon(ui: &egui::Ui, c: Pos2) {
    let stroke = Stroke::new(1.6, Color32::WHITE);
    ui.painter().circle_stroke(c, 9.0, stroke);
    ui.painter()
        .add(Shape::line(vec![c - vec2(0.0, 5.5), c, c - vec2(4.5, 0.0)], stroke));
}

fn calculator_icon(ui: &egui::Ui, c: Pos2) {
    let stroke = Stroke::new(1.5, Color32::WHITE);
    let body = Rect::from_center_size(c, vec2(14.0, 20.0));
    ui.painter().rect_stroke(body, 2.5, stroke, StrokeKind::Middle);
    let screen = Rect::from_min_size(body.min + vec2(3.0, 3.0), vec2(8.0, 3.0));
    ui.painter().rect_filled(screen, 0.5, Color32::WHITE);
    for row in 0..3 {
        for col in 0..3 {
            let dot = body.min + vec2(3.6 + col as f32 * 3.4, 9.6 + row as f32 * 3.4);
            ui.painter().circle_filled(dot, 1.0, Color32::WHITE);
        }
    }
}

fn backspace_icon(ui: &egui::Ui, c: Pos2, h: f32, color: Color32) {
    let stroke = Stroke::new((h * 0.08).max(1.4), color);
    let (w, h) = (h * 0.72, h * 0.5);
    let outline = [(-w, 0.0), (-w * 0.4, -h), (w, -h), (w, h), (-w * 0.4, h)];
    ui.painter().add(Shape::closed_line(
        outline.map(|(x, y)| c + vec2(x, y)).to_vec(),
        stroke,
    ));
    let (x, r) = (c + vec2(w * 0.28, 0.0), h * 0.42);
    ui.painter().line_segment([x + vec2(-r, -r), x + vec2(r, r)], stroke);
    ui.painter().line_segment([x + vec2(-r, r), x + vec2(r, -r)], stroke);
}

fn root_icon(ui: &egui::Ui, c: Pos2, index: &str, size: f32, color: Color32) {
    let at = |x: f32, y: f32| c + vec2(x, y) * size;
    let sign = vec![
        at(-0.5, 0.1),
        at(-0.36, 0.02),
        at(-0.18, 0.45),
        at(0.05, -0.55),
        at(0.72, -0.55),
    ];
    ui.painter().add(Shape::line(sign, Stroke::new(1.3, color)));
    ui.painter().text(
        at(-0.5, -0.38),
        Align2::CENTER_CENTER,
        index,
        FontId::proportional(size * 0.6),
        color,
    );
    ui.painter().text(
        at(0.36, 0.02),
        Align2::CENTER_CENTER,
        "x",
        FontId::proportional(size * 0.95),
        color,
    );
}

impl eframe::App for CalculatorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
        #[cfg(target_os = "android")]
        if ui.input(|i| i.key_pressed(egui::Key::BrowserBack)) {
            if self.open != Open::Nothing {
                self.open = Open::Nothing;
                ui.ctx().request_repaint();
            } else if let Some(app) = &self.android
                && let Err(e) = android::leave(app)
            {
                log::warn!("could not leave the app: {e}");
            }
        }
    }
}
