use crate::{
    chip,
    model::{Dialog, Job, Model, Tab, category, download_size, matches},
};
use eframe::egui::{
    text::{LayoutJob, TextWrapping},
    *,
};
use egui_phosphor::regular as icon;
use std::time::Duration;

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
const BG: Color32 = rgb(0x0b1017);
const SURFACE: Color32 = rgb(0x111923);
const BORDER: Color32 = rgb(0x24313f);
const WHITE: Color32 = rgb(0xf1f6fb);
const SOFT: Color32 = rgb(0xbac8d8);
const MUTED: Color32 = rgb(0x93a7bc);
const MINT: Color32 = rgb(0x63ecd1);
const AMBER: Color32 = rgb(0xffc573);
const BLUE: Color32 = rgb(0x83bbff);
const PURPLE: Color32 = rgb(0xb2a4ff);
const INK: Color32 = rgb(0x062721);
const HEAVY: &str = "semibold";
const ICON: &str = "icons";
const HEIGHT: f32 = 60.0;

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}
fn bold(size: f32) -> FontId {
    FontId::new(size, family(HEAVY))
}
fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
fn symbol(size: f32) -> FontId {
    FontId::new(size, family(ICON))
}
fn title(text: &str, size: f32) -> RichText {
    RichText::new(text).font(bold(size)).color(WHITE)
}

fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    // Read system fonts at runtime. Retain egui's bundled fallbacks.
    let system = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join("Fonts");
    let mut add = |file: &str, name: &str| {
        if let Ok(bytes) = std::fs::read(system.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            true
        } else {
            false
        }
    };
    let normal = add("segoeui.ttf", "Segoe UI");
    let heavy = add("seguisb.ttf", "Segoe Semibold");
    let faces = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    if normal {
        faces.insert(0, "Segoe UI".into());
    }
    let mut strong = faces.clone();
    if heavy {
        strong.insert(0, "Segoe Semibold".into());
    }
    fonts.families.insert(family(HEAVY), strong);
    fonts.font_data.insert(
        ICON.into(),
        egui_phosphor::Variant::Regular.font_data().into(),
    );
    fonts.families.insert(family(ICON), vec![ICON.into()]);
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    ctx.style_mut(|style| {
        style.visuals.override_text_color = Some(SOFT);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = SURFACE;
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        style.visuals.selection.bg_fill = rgb(0x206759);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, MINT);
        style.text_styles.insert(TextStyle::Body, regular(15.));
        style.spacing.item_spacing = vec2(0., 0.);
        style.interaction.selectable_labels = false;
    });
}

pub struct App {
    m: Model,
}

fn line(p: &Painter, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(1.));
    let g = p.layout_job(job);
    p.galley(at - vec2(0., g.size().y * 0.5), g, color);
}
fn glyph(p: &Painter, pos: Pos2, icon: &str, size: f32, color: Color32) {
    p.text(pos, Align2::CENTER_CENTER, icon, symbol(size), color);
}
fn clickable(ui: &Ui, rect: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    let r = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            7,
            Stroke::new(1.0_f32, MINT),
            StrokeKind::Outside,
        );
    }
    r
}

fn button(ui: &Ui, rect: Rect, text: &str, icon: &str, primary: bool) -> Response {
    let response = clickable(ui, rect, text, text);
    let hover = response.hovered();
    let (bg, fg) = match (primary, hover) {
        (true, true) => (rgb(0x8df8df), INK),
        (true, false) => (MINT, INK),
        (false, true) => (rgb(0x233341), WHITE),
        (false, false) => (rgb(0x17222e), SOFT),
    };
    let p = ui.painter();
    p.rect_filled(rect, 8, bg);
    if !primary {
        p.rect_stroke(rect, 8, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    }
    let mid = rect.center();
    let g = p.layout_no_wrap(text.to_owned(), bold(14.), fg);
    let x = mid.x - (g.size().x + if icon.is_empty() { 0. } else { 26. }) / 2.;
    if !icon.is_empty() {
        glyph(p, pos2(x + 9., mid.y), icon, 18., fg);
    }
    p.galley(
        pos2(2. * mid.x - x - g.size().x, mid.y - g.size().y / 2.),
        g,
        fg,
    );
    response
}

fn device_icon(class: &str) -> (&'static str, Color32) {
    match class.to_ascii_lowercase().as_str() {
        "net" | "network adapters" => (icon::WIFI_HIGH, BLUE),
        "monitor" => (icon::MONITOR, BLUE),
        "display" | "display adapters" => (icon::GRAPHICS_CARD, PURPLE),
        "keyboard" => (icon::KEYBOARD, BLUE),
        "mouse" => (icon::MOUSE, BLUE),
        "bluetooth" => (icon::BLUETOOTH, BLUE),
        "camera" | "image" => (icon::CAMERA, PURPLE),
        "usb" | "usbdevice" => (icon::USB, MINT),
        "battery" => (icon::BATTERY_CHARGING, MINT),
        "diskdrive" | "scsiadapter" | "volume" => (icon::HARD_DRIVE, AMBER),
        "audioendpoint" | "media" | "audio" => (icon::SPEAKER_HIGH, PURPLE),
        "processor" | "firmware" => (icon::CPU, AMBER),
        "printer" | "printqueue" => (icon::PRINTER, BLUE),
        "system" | "extension" => (icon::CIRCUITRY, MINT),
        "softwarecomponent" | "softwaredevice" => (icon::PACKAGE, BLUE),
        _ => (icon::DEVICES, rgb(0x96c4d5)),
    }
}

fn badge(p: &Painter, pos: Pos2, class: &str) {
    let (name, tint) = device_icon(class);
    p.rect_filled(
        Rect::from_center_size(pos, vec2(35., 35.)),
        9,
        tint.gamma_multiply(0.11),
    );
    glyph(p, pos, name, 21., tint);
}

impl App {
    pub fn new(ctx: &Context) -> Self {
        style(ctx);
        let mut m = Model::default();
        m.scan(ctx, false);
        Self { m }
    }

    fn header(&mut self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.), Sense::hover());
        let p = ui.painter();
        let c = r.left_center() + vec2(16., 0.);
        for (y, col) in [(6., rgb(0x209f97)), (1., rgb(0x35d7ba)), (-5., MINT)] {
            let at = c + vec2(0., y);
            p.add(Shape::convex_polygon(
                vec![
                    at - vec2(15., 0.),
                    at - vec2(0., 7.),
                    at + vec2(15., 0.),
                    at + vec2(0., 7.),
                ],
                col,
                Stroke::new(1.6_f32, BG),
            ));
        }
        let name = p.text(
            c + vec2(27., -1.),
            Align2::LEFT_CENTER,
            "DriverDeck",
            bold(22.),
            WHITE,
        );
        p.text(
            name.right_center() + vec2(11., 2.),
            Align2::LEFT_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION")),
            regular(13.),
            MUTED,
        );
        let help = Rect::from_center_size(r.right_center() - vec2(73., 0.), vec2(146., 34.));
        let resp = clickable(ui, help, "privacy", "Privacy and help");
        let col = if resp.hovered() { MINT } else { SOFT };
        glyph(
            p,
            help.left_center() + vec2(16., 0.),
            icon::SHIELD_CHECK,
            19.,
            col,
        );
        p.text(
            help.left_center() + vec2(32., 0.),
            Align2::LEFT_CENTER,
            "Privacy & help",
            bold(14.),
            col,
        );
        if resp.clicked() {
            self.m.dialog = Some(Dialog::About);
        }
    }

    fn banner(&mut self, ui: &mut Ui) {
        let m = &mut self.m;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 166.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 14, rgb(0x10242c));
        let g = r.shrink2(vec2(14., 0.));
        for i in 0..48 {
            let a = i as f32 / 48.;
            let b = (i + 1) as f32 / 48.;
            let x = |k: f32| g.left() + g.width() * k;
            let color = Color32::from_rgb(16, 36 + (15. * a) as u8, 44 + (12. * a) as u8);
            p.rect_filled(
                Rect::from_min_max(pos2(x(a), g.top()), pos2(x(b) + 1., g.bottom())),
                0,
                color,
            );
        }
        p.rect_filled(
            Rect::from_min_max(r.right_top() - vec2(40., 0.), r.right_bottom()),
            CornerRadius {
                ne: 14,
                se: 14,
                nw: 0,
                sw: 0,
            },
            rgb(0x103338),
        );
        let phase = m.job.map(|_| ui.input(|i| (i.time * 0.58).fract() as f32));
        let artwork = Rect::from_min_size(r.right_top() - vec2(430., 0.), vec2(430., 166.));
        let clip = Rect::from_min_max(
            r.left_top() + vec2(386., 1.),
            r.right_bottom() - vec2(2., 1.),
        );
        chip::draw(&p.with_clip_rect(clip), artwork, phase);
        p.rect_stroke(
            r,
            14,
            Stroke::new(1.0_f32, rgb(0x22434a)),
            StrokeKind::Inside,
        );
        let n = m.offers.len();
        let elapsed = m.started.elapsed().as_secs();
        let headline = match m.job {
            Some(Job::Inventory) => "Reading devices".into(),
            Some(Job::Checking) => "Checking for updates".into(),
            Some(Job::Installing) => "Updating driver".into(),
            None if m.restart => "Restart required".into(),
            None if m.checked.is_none() && n > 0 => "Cached driver updates".into(),
            None if m.checked.is_none() => "Driver overview".into(),
            None if n == 0 => "No updates offered".into(),
            None if n == 1 => "1 driver update available".into(),
            None => format!("{n} driver updates available"),
        };
        let subtitle = match m.job {
            Some(Job::Inventory) => "Reading driver information from this PC.".into(),
            Some(Job::Checking) if elapsed >= 30 => {
                "Windows Update can take a few minutes. Browse devices while you wait.".into()
            }
            Some(Job::Checking) => "Searching Windows Update for compatible drivers.".into(),
            Some(Job::Installing) => "Follow the Windows prompts to finish the update.".into(),
            None if m.restart => "Restart Windows to finish installing the driver.".into(),
            None if m.checked.is_some() && n == 0 => {
                "Windows Update has no driver updates for this PC.".into()
            }
            None if m.checked.is_some() => "Review each package before you install it.".into(),
            None if n > 0 => "Read-only results. Check online again to verify availability.".into(),
            None if m.inventory_error.is_some() => {
                "You can still search Windows Update for drivers.".into()
            }
            None => format!(
                "{} devices detected. Check Windows Update for drivers.",
                m.devices.len()
            ),
        };
        let x = r.left() + 26.;
        let w = r.width() - 314.;
        line(p, pos2(x, r.top() + 39.), w, &headline, bold(28.), WHITE);
        line(
            p,
            pos2(x, r.top() + 75.),
            w,
            &subtitle,
            regular(15.),
            rgb(0xb2cace),
        );
        let action = Rect::from_min_size(pos2(x, r.top() + 102.), vec2(188., 40.));
        if m.job.is_some() {
            Spinner::new().color(MINT).paint_at(
                ui,
                Rect::from_center_size(action.left_center() + vec2(11., 0.), vec2(19., 19.)),
            );
            p.text(
                action.left_center() + vec2(34., 0.),
                Align2::LEFT_CENTER,
                format!("In progress   ·   {}:{:02}", elapsed / 60, elapsed % 60),
                bold(14.),
                MINT,
            );
        } else if m.restart {
            glyph(
                p,
                action.left_center() + vec2(10., 0.),
                icon::CLOCK_CLOCKWISE,
                22.,
                AMBER,
            );
            p.text(
                action.left_center() + vec2(32., 0.),
                Align2::LEFT_CENTER,
                "Restart manually when ready",
                bold(14.),
                AMBER,
            );
        } else {
            let label = if m.checked.is_some() {
                "Check again"
            } else {
                "Check for updates"
            };
            if button(ui, action, label, icon::ARROWS_CLOCKWISE, true)
                .on_hover_text("Check Windows Update (F5)")
                .clicked()
            {
                m.scan(ui.ctx(), true);
            }
            if let Some(time) = m.checked {
                let since = time.elapsed().as_secs() / 60;
                let label = if since == 0 {
                    "Checked just now".into()
                } else {
                    format!("Checked {since} min ago")
                };
                line(
                    p,
                    action.right_center() + vec2(16., 0.),
                    175.,
                    &label,
                    regular(13.),
                    SOFT,
                );
                ui.ctx().request_repaint_after(Duration::from_secs(30));
            }
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let m = &mut self.m;
        let issues = m.devices.iter().filter(|d| d.problem.is_some()).count();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.), Sense::hover());
        let p = ui.painter();
        let y = r.center().y;
        let mut x = r.left();
        for (tab, text, count) in [
            (Tab::Devices, "Devices", Some(m.devices.len())),
            (
                Tab::Updates,
                "Updates",
                (m.checked.is_some() || !m.offers.is_empty()).then_some(m.offers.len()),
            ),
            (Tab::Issues, "Issues", Some(issues)),
        ] {
            let active = tab == m.tab;
            let w = if tab == Tab::Issues { 84. } else { 107. };
            let rect = Rect::from_min_size(pos2(x, y - 20.), vec2(w, 40.));
            let rsp = clickable(ui, rect, text, text);
            let col = if active {
                MINT
            } else if rsp.hovered() {
                WHITE
            } else {
                SOFT
            };
            let label = p.text(pos2(x, y), Align2::LEFT_CENTER, text, bold(16.), col);
            let mut end = label.right();
            if let Some(n) = count {
                let tint = if tab == Tab::Issues && n > 0 {
                    AMBER
                } else {
                    col
                };
                let len = if n >= 1000 {
                    44.
                } else if n >= 100 {
                    36.
                } else if n >= 10 {
                    28.
                } else {
                    22.
                };
                let b = Rect::from_min_size(pos2(end + 8., y - 10.), vec2(len, 21.));
                p.rect_filled(b, 8, tint.gamma_multiply(0.115));
                p.text(
                    b.center(),
                    Align2::CENTER_CENTER,
                    n.to_string(),
                    bold(12.),
                    tint,
                );
                end = b.right();
            }
            if active {
                p.rect_filled(
                    Rect::from_min_size(pos2(x, y + 23.), vec2(end - x, 2.)),
                    1,
                    MINT,
                );
            }
            if rsp.clicked() {
                m.switch(tab);
            }
            x += w + 21.;
        }
        let search = Rect::from_min_size(
            pos2(r.right() - r.width().min(900.) * 0.33, y - 18.),
            vec2(r.width().min(900.) * 0.33, 36.),
        );
        let focus =
            ui.input(|i| i.modifiers.command && i.key_pressed(Key::F)) && m.dialog.is_none();
        p.rect_filled(search, 8, SURFACE);
        glyph(
            p,
            search.left_center() + vec2(19., 0.),
            icon::MAGNIFYING_GLASS,
            18.,
            MUTED,
        );
        let field = Rect::from_min_max(
            search.left_top() + vec2(36., 6.),
            search.right_bottom() - vec2(28., 6.),
        );
        let rsp = ui.new_child(UiBuilder::new().max_rect(field)).add(
            TextEdit::singleline(&mut m.query)
                .font(regular(14.))
                .hint_text(if m.tab == Tab::Updates {
                    "Search updates"
                } else {
                    "Search devices"
                })
                .frame(false)
                .desired_width(field.width())
                .text_color(WHITE),
        );
        if focus {
            rsp.request_focus();
        }
        if rsp.changed() {
            m.scroll_reset = true;
        }
        ui.painter().rect_stroke(
            search,
            8,
            Stroke::new(1.0_f32, if rsp.has_focus() { MINT } else { BORDER }),
            StrokeKind::Inside,
        );
        if !m.query.is_empty() {
            let clear =
                Rect::from_center_size(search.right_center() - vec2(16., 0.), vec2(24., 24.));
            glyph(ui.painter(), clear.center(), icon::X, 14., SOFT);
            if clickable(ui, clear, "clear", "Clear search").clicked()
                || (m.dialog.is_none() && ui.input(|i| i.key_pressed(Key::Escape)))
            {
                m.query.clear();
                m.scroll_reset = true;
            }
        }
    }
}
fn shown(s: &str) -> &str {
    if s.trim().is_empty() { "—" } else { s }
}

fn columns(r: Rect, updates: bool) -> [f32; 5] {
    let x = r.left();
    let w = r.width();
    if updates {
        [
            x + 16.,
            x + w * 0.47,
            x + w * 0.62,
            x + w * 0.75,
            r.right() - 112.,
        ]
    } else {
        [
            x + 16.,
            x + w * 0.37,
            x + w * 0.55,
            x + w * 0.72,
            r.right() - 135.,
        ]
    }
}

impl App {
    fn row(&mut self, ui: &mut Ui, i: usize) {
        let m = &mut self.m;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        let p = ui.painter();
        let updates = m.tab == Tab::Updates;
        let [x, b, c, d, e] = columns(r, updates);
        let y = r.center().y;
        let (name, desc, class, mid, third, fourth, action) = if updates {
            let o = &m.offers[i];
            let model = if o.model.is_empty() || o.model == o.title {
                category(&o.class)
            } else {
                &o.model
            };
            (
                o.title.as_str(),
                model,
                o.class.as_str(),
                if o.optional { "Optional" } else { "Standard" },
                o.date.as_str(),
                download_size(o.size),
                Dialog::Offer(i),
            )
        } else {
            let dev = &m.devices[i];
            (
                dev.name.as_str(),
                category(&dev.class),
                dev.class.as_str(),
                shown(&dev.provider),
                shown(&dev.version),
                shown(&dev.date).to_string(),
                Dialog::Device(i),
            )
        };
        let rsp = clickable(
            ui,
            r.shrink2(vec2(3., 2.)),
            ("row", i),
            &format!("{name}, {desc}, {mid}, {third}, {fourth}. View details"),
        );
        if rsp.hovered() || rsp.has_focus() {
            p.rect_filled(r.shrink(1.), 5, rgb(0x192632));
        }
        p.hline(
            r.x_range(),
            r.bottom() - 0.5,
            Stroke::new(1.0_f32, rgb(0x202c39)),
        );
        badge(p, pos2(x + 17.5, y), class);
        line(
            p,
            pos2(x + 47., y - 10.),
            b - x - 62.,
            name,
            bold(14.5),
            WHITE,
        );
        line(
            p,
            pos2(x + 47., y + 10.),
            b - x - 62.,
            desc,
            regular(13.),
            MUTED,
        );
        line(
            p,
            pos2(b, y),
            c - b - 10.,
            mid,
            regular(14.),
            if updates { BLUE } else { SOFT },
        );
        line(p, pos2(c, y), d - c - 10., shown(third), regular(14.), SOFT);
        line(p, pos2(d, y), e - d - 8., &fourth, regular(14.), SOFT);
        if updates {
            let review = Rect::from_min_size(pos2(e, y - 15.), vec2(90., 30.));
            p.rect_filled(
                review,
                7,
                MINT.gamma_multiply(if rsp.hovered() { 0.2 } else { 0.10 }),
            );
            p.rect_stroke(
                review,
                7,
                Stroke::new(1.0_f32, rgb(0x295550)),
                StrokeKind::Inside,
            );
            p.text(
                review.center() - vec2(8., 0.),
                Align2::CENTER_CENTER,
                "Review",
                bold(13.5),
                MINT,
            );
            glyph(
                p,
                review.right_center() - vec2(16., 0.),
                icon::ARROW_RIGHT,
                14.,
                MINT,
            );
        } else {
            let device = &m.devices[i];
            let (state, color) = if let Some(code) = device.problem {
                (format!("Code {code}"), AMBER)
            } else if m.offers.iter().any(|o| matches(device, o)) {
                ("Update".into(), BLUE)
            } else if device.version.is_empty() {
                ("No version".into(), MUTED)
            } else {
                ("Installed".into(), MINT)
            };
            p.circle_filled(pos2(e + 3., y + 1.), 3., color);
            line(p, pos2(e + 14., y), 90., &state, regular(13.5), color);
            glyph(p, pos2(r.right() - 22., y), icon::CARET_RIGHT, 15., MUTED);
        }
        if rsp.clicked() {
            m.dialog = Some(action);
        }
    }

    fn table(&mut self, ui: &mut Ui) {
        let rows = self.m.rows();
        let r = ui.available_rect_before_wrap();
        let p = ui.painter().clone();
        p.rect_filled(r, 11, SURFACE);
        p.rect_stroke(r, 11, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        if rows.is_empty() {
            let (ico, label, sub) = if !self.m.query.trim().is_empty() {
                (
                    icon::MAGNIFYING_GLASS,
                    "No matches",
                    "Try a different name, provider, or version.",
                )
            } else if self.m.tab == Tab::Updates {
                if self.m.job == Some(Job::Checking) {
                    (
                        icon::CLOUD,
                        "Checking Windows Update",
                        "You can browse your devices while the check runs.",
                    )
                } else if self.m.checked.is_some() {
                    (
                        icon::CLOUD_CHECK,
                        "No driver updates offered",
                        "Windows Update has no applicable packages at the moment.",
                    )
                } else if self.m.restart {
                    (
                        icon::CLOCK,
                        "Restart pending",
                        "Restart Windows to finish the driver installation.",
                    )
                } else {
                    (
                        icon::CLOUD_ARROW_DOWN,
                        "No update check yet",
                        "Choose Check for updates to search Windows Update.",
                    )
                }
            } else if self.m.inventory_error.is_some() {
                (
                    icon::WARNING,
                    "Device list unavailable",
                    "Try checking again.",
                )
            } else if self.m.tab == Tab::Issues && !self.m.devices.is_empty() {
                (
                    icon::CHECK_CIRCLE,
                    "No device issues reported",
                    "Windows has no problem codes for the devices listed.",
                )
            } else if self.m.job.is_some() {
                (
                    icon::DEVICES,
                    "Reading devices",
                    "Looking up local driver information.",
                )
            } else {
                (icon::DEVICES, "No devices found", "Try checking again.")
            };
            let c = r.center();
            glyph(&p, c - vec2(0., 34.), ico, 32., MINT);
            p.text(
                c + vec2(0., 4.),
                Align2::CENTER_CENTER,
                label,
                bold(17.),
                WHITE,
            );
            p.text(
                c + vec2(0., 30.),
                Align2::CENTER_CENTER,
                sub,
                regular(14.),
                MUTED,
            );
            return;
        }
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        p.rect_filled(
            head.shrink(1.),
            CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            rgb(0x151f2b),
        );
        p.hline(head.x_range(), head.bottom(), Stroke::new(1.0_f32, BORDER));
        let updates = self.m.tab == Tab::Updates;
        let labels = if updates {
            [
                "Driver package",
                "Type",
                "Driver date",
                "Max size",
                "Action",
            ]
        } else {
            ["Device", "Provider", "Version", "Driver date", "Status"]
        };
        for (x, txt) in columns(head, updates).into_iter().zip(labels) {
            p.text(
                pos2(x, head.center().y),
                Align2::LEFT_CENTER,
                txt,
                bold(13.),
                MUTED,
            );
        }
        let mut scroll = ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("device list");
        if std::mem::take(&mut self.m.scroll_reset) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show_rows(ui, HEIGHT, rows.len(), |ui, range| {
            for ix in range {
                self.row(ui, rows[ix]);
            }
        });
    }
}

fn field(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui(vec2(128., 22.), |ui| {
            ui.set_min_width(128.);
            ui.label(RichText::new(label).color(MUTED).size(14.));
        });
        ui.vertical(|ui| {
            ui.label(RichText::new(shown(value)).color(WHITE).size(14.));
        });
    });
    ui.add_space(5.);
}

fn section(ui: &mut Ui, label: &str, body: &str) {
    ui.add_space(10.);
    ui.label(title(label, 16.));
    ui.add_space(4.);
    ui.label(body);
    ui.add_space(4.);
}

fn warning(ui: &mut Ui, message: &str) {
    ui.add_space(8.);
    Frame::new()
        .fill(rgb(0x302a23))
        .inner_margin(12)
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(message).size(14.).color(AMBER));
        });
}

impl App {
    fn dialog(&mut self, ctx: &Context, dialog: Dialog) {
        let mut close = false;
        let mut next = None;
        let mut install = None;
        let m = &self.m;
        let modal = Modal::new(Id::new("details"))
            .frame(Frame::new().fill(SURFACE).stroke(Stroke::new(1.0_f32,BORDER)).corner_radius(15).inner_margin(24))
            .backdrop_color(Color32::from_black_alpha(175))
            .show(ctx,|ui| {
                ui.set_width(498.);
                let heading=match dialog {Dialog::About=>"Privacy & help",Dialog::Device(_)=>"Device details",Dialog::Offer(_)=>"Review driver update"};
                let (head,_)=ui.allocate_exact_size(vec2(ui.available_width(),32.),Sense::hover());
                ui.painter().text(head.left_center(),Align2::LEFT_CENTER,heading,bold(22.),WHITE);
                let x=Rect::from_center_size(head.right_center()-vec2(14.,0.),vec2(28.,28.));
                glyph(ui.painter(),x.center(),icon::X,18.,SOFT);
                close=clickable(ui,x,"x","Close dialog").clicked();
                ui.add_space(14.);
                ScrollArea::vertical().id_salt(format!("{heading}-body")).max_height((ctx.content_rect().height()-203.).max(140.)).show(ui,|ui| {
                    ui.set_width(ui.available_width());
                    match dialog {
                        Dialog::About=>{
                            section(ui,"Local inventory","DriverDeck reads present Plug and Play devices, driver details and Windows problem codes. Hardware IDs help match updates in memory. There’s no account, analytics, or saved device report.");
                            section(ui,"Windows Update","Checking contacts the update service configured on your PC. Windows can send device and system information to that service and keep its own logs. Manufacturer-only downloads won’t appear here.");
                            section(ui,"Choosing an update","Choose Review to inspect a package. Windows asks for administrator access before installation. You’ll see the exact package again and can decline. DriverDeck never restarts the PC for you.");
                            section(ui,"Keyboard shortcuts","F5 checks for updates. Ctrl+F focuses search. Escape closes a dialog or clears search.");
                        }
                        Dialog::Device(i)=>{
                            let d=&m.devices[i];
                            ui.label(title(&d.name,18.));ui.add_space(16.);
                            field(ui,"Device class",category(&d.class));
                            field(ui,"Provider",&d.provider);
                            field(ui,"Driver version",&d.version);
                            field(ui,"Driver date",&d.date);
                            if let Some(code)=d.problem {
                                let reason=match code {
                                    10=>"The device cannot start.",
                                    22=>"This device is disabled.",
                                    28=>"Drivers are missing for this device.",
                                    43=>"Windows stopped this device after it reported a problem.",
                                    _=>"See Device Manager for diagnostic details."
                                };
                                warning(ui,&format!("Windows reported code {code}. {reason}"));
                            }
                            let linked:Vec<_>=m.offers.iter().enumerate().filter(|(_,o)|matches(d,o)).collect();
                            if linked.is_empty() {
                                let text=if m.checked.is_some(){"No update matched this device’s IDs. See Updates for all packages Windows offered."}
                                    else if m.job.is_some() {"A task is in progress."}
                                    else {"Check for updates to see packages offered by Windows."};
                                section(ui,"Windows Update",text);
                            } else {
                                section(ui,"Possible matches","Windows decides where each package applies.");
                                for (index,o) in linked {
                                    ui.add_space(8.);
                                    if ui.add(Button::new(RichText::new(format!("Review   ·   {}",o.title)).color(MINT)).wrap().min_size(vec2(0.,36.))).clicked() {
                                        next=Some(Dialog::Offer(index));
                                    }
                                }
                            }
                        }
                        Dialog::Offer(i)=>{
                            let o=&m.offers[i];
                            ui.label(title(&o.title,18.));ui.add_space(16.);
                            field(ui,"Source","Windows Update");
                            field(ui,"Type",if o.optional{"Optional driver"}else{"Driver"});
                            field(ui,"Device model",&o.model);
                            field(ui,"Provider",&o.provider);
                            field(ui,"Package date",&o.date);
                            field(ui,"Max download",&download_size(o.size));
                            let candidates:Vec<_>=m.devices.iter().filter(|d|matches(d,o)).collect();
                            if candidates.is_empty() {
                                section(ui,"Device matching","Windows offered this package without a local ID match. Windows determines which devices it applies to.");
                            } else {
                                ui.add_space(8.);
                                ui.label(title("Possible device matches",16.));
                                for d in &candidates {
                                    ui.add_space(4.);
                                    ui.label(&d.name);
                                    ui.label(RichText::new(format!("Installed   {}   ·   {}",shown(&d.version),shown(&d.date))).size(14.).color(MUTED));
                                }
                            }
                            let older=candidates.iter().any(|d|!o.date.is_empty() && !d.date.is_empty() && o.date < d.date);
                            if older {warning(ui,"The offered driver date is older than an installed driver date. Check compatibility before proceeding.");}
                            else if o.optional {warning(ui,"Optional drivers may be older. Install only if you need this package.");}
                            ui.add_space(12.);
                            if m.checked.is_none() {
                                warning(ui,"Cached information only. Complete a live check before installing.");
                            } else {
                                ui.label("Save your work. One package can affect several devices and a restart may be needed. After administrator approval, confirm the package to install it.");
                            }
                        }
                    }
                });
                ui.add_space(18.);
                let (bottom,_)=ui.allocate_exact_size(vec2(ui.available_width(),40.),Sense::hover());
                if let Dialog::Offer(i)=dialog && m.checked.is_some() && m.job.is_none() && !m.restart {
                    let cancel=Rect::from_min_size(bottom.min,vec2(95.,40.));
                    if button(ui,cancel,"Cancel","",false).clicked(){close=true;}
                    let action=Rect::from_min_size(bottom.right_top()-vec2(202.,0.),vec2(202.,40.));
                    if button(ui,action,"Continue to install",icon::SHIELD_CHECK,true).clicked(){install=Some(i);}
                } else {
                    let action=Rect::from_min_size(bottom.right_top()-vec2(100.,0.),vec2(100.,40.));
                    if button(ui,action,"Done","",true).clicked(){close=true;}
                }
            });
        if let Some(i) = install {
            self.m.request_install(ctx, i);
        } else if let Some(next) = next {
            self.m.dialog = Some(next);
        } else if close || modal.should_close() {
            self.m.dialog = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.m.poll(ctx);
        if self.m.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(125));
        }
        if self.m.job == Some(Job::Installing) && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.m.notice = Some((
                "Wait for Windows Update to finish before closing DriverDeck.".into(),
                true,
            ));
        }
        if self.m.dialog.is_none() && !self.m.restart && ctx.input(|i| i.key_pressed(Key::F5)) {
            self.m.scan(ctx, true);
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin {
                left: 26,
                right: 26,
                top: 0,
                bottom: 22,
            }))
            .show(ctx, |ui| {
                self.header(ui);
                self.banner(ui);
                let message = self
                    .m
                    .inventory_error
                    .as_ref()
                    .map(|msg| (msg.clone(), true))
                    .or_else(|| self.m.notice.clone());
                if let Some((msg, error)) = message {
                    ui.add_space(10.);
                    let tint = if error { AMBER } else { MINT };
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
                    ui.painter().rect_filled(r, 6, tint.gamma_multiply(0.1));
                    glyph(
                        ui.painter(),
                        r.left_center() + vec2(18., 0.),
                        icon::INFO,
                        17.,
                        tint,
                    );
                    line(
                        ui.painter(),
                        r.left_center() + vec2(35., 0.),
                        r.width() - 72.,
                        &msg,
                        regular(14.),
                        tint,
                    );
                    let end =
                        Rect::from_center_size(r.right_center() - vec2(17., 0.), vec2(28., 28.));
                    glyph(ui.painter(), end.center(), icon::X, 15., tint);
                    if clickable(ui, end, "dismiss", "Dismiss").clicked()
                        && self.m.inventory_error.take().is_none()
                    {
                        self.m.notice = None;
                    }
                    if ui.rect_contains_pointer(r) {
                        ui.response().on_hover_text(msg);
                    }
                }
                self.toolbar(ui);
                self.table(ui);
            });
        if let Some(dialog) = self.m.dialog {
            self.dialog(ctx, dialog);
        }
    }
}
