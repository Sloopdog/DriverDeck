//! Vector illustration for the right-hand side of the status banner.

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, vec2};
use std::f32::consts::TAU;

const fn ink(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Feathered ellipses share the egui white texture with the rest of the drawing.
fn glow(p: &Painter, c: Pos2, radius: Vec2, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, color);
    for i in 0..32 {
        let point = c + radius * Vec2::angled(TAU * i as f32 / 32.);
        mesh.colored_vertex(point, Color32::TRANSPARENT);
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 32);
    }
    p.add(mesh);
}

fn traces(p: &Painter, c: Pos2, phase: Option<f32>) {
    let mint = ink(0x49e6ba);
    // Each lead runs diagonally out from a row of pins, turns horizontally,
    // then jogs to a via. Vary the destinations on each side of the board.
    for (quadrant, (sx, sy)) in [(-1., -1.), (1., 1.), (1., -1.), (-1., 1.)]
        .into_iter()
        .enumerate()
    {
        let at = |x: f32, y: f32| c + vec2(sx * x, sy * y);
        for (lane, &elbow) in [77., 68., 56., 48., 37., 24., 11.].iter().enumerate() {
            let i = quadrant * 7 + lane;
            let start = 6. + 13. * lane as f32;
            let rise = (94. - start) * 0.5;
            let bend = start + 2. * (elbow - rise);
            let run = [23., 50., 16., 36., 61., 13., 37.][(i * 3 + quadrant) % 7];
            let jog = [0., 0., 7., 0., 6., 0., 7.][lane];
            let tail = if i % 4 == 1 { 64. } else { 0. };
            let end = bend + run;
            let points = [
                at(start, rise),
                at(bend, elbow),
                at(end, elbow),
                at(end + 2. * jog, elbow + jog),
                at(end + 2. * jog + tail, elbow + jog),
            ];
            let brightness = [0.23, 0.47, 0.18, 0.31, 0.55][i % 5];
            let fade = |point: Pos2| ((point.x - c.x + 244.) / 114.).clamp(0., 1.);
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let segments = (a.distance(b) / 22.).ceil() as usize;
                for j in 0..segments {
                    let t = |j: usize| a.lerp(b, j as f32 / segments as f32);
                    let opacity = fade(t(j)) * brightness;
                    p.line_segment([t(j), t(j + 1)], (1., mint.gamma_multiply(opacity)));
                }
            }
            let via = points[4];
            let strength = fade(via);
            if i % 3 == 0 {
                glow(
                    p,
                    via,
                    Vec2::splat(10.),
                    mint.gamma_multiply(0.34 * strength),
                );
                p.circle_filled(via, 1.9, ink(0x9effde).gamma_multiply(strength));
            } else {
                p.circle_stroke(
                    via,
                    2.,
                    (1., mint.gamma_multiply(strength * brightness * 1.8)),
                );
            }
            if let Some(time) = phase.filter(|_| i % 3 == 1) {
                let t = (time + i as f32 * 0.37).fract();
                let dot = points[0]
                    .lerp(points[1], (t * 2.).min(1.))
                    .lerp(points[2], (t * 2. - 1.).max(0.));
                let pulse = (t * TAU * 0.5).sin() * fade(dot);
                glow(p, dot, Vec2::splat(8.), mint.gamma_multiply(0.62 * pulse));
                p.circle_filled(dot, 1.5, ink(0xebfff7).gamma_multiply(pulse));
            }
        }
    }
}

// The four pairs of vertices are the clipped corners of a square in a 2:1
// isometric projection. Indices 2 through 7 form the visible front edge.
fn outline(c: Pos2, r: f32) -> [Pos2; 8] {
    let d = r * 0.076;
    let h = (r - d) / 2.;
    [
        (-d, -h),
        (d, -h),
        (r - d, -d / 2.),
        (r - d, d / 2.),
        (d, h),
        (-d, h),
        (d - r, d / 2.),
        (d - r, -d / 2.),
    ]
    .map(|(x, y)| c + vec2(x, y))
}

fn plate(p: &Painter, c: Pos2, r: f32, depth: f32, palette: [u32; 4]) {
    let [left, right, wall, edge] = palette.map(ink);
    let top = outline(c, r);
    let down = vec2(0., depth);
    let mut mesh = Mesh::default();
    for &v in &top {
        let d = (v - c) / r;
        mesh.colored_vertex(v, left.lerp_to_gamma(right, 0.5 + d.x * 0.5 + d.y * 0.69));
    }
    // Keep a broad, continuous highlight across the brushed upper surface.
    for i in 1..7 {
        mesh.add_triangle(0, i, i + 1);
    }
    for (i, pair) in top[2..].windows(2).enumerate() {
        let shade = [0.86, 0.50, 1., 0.82, 1.][i];
        let base = mesh.vertices.len() as u32;
        for &v in pair {
            mesh.colored_vertex(v, ink(0x061620).lerp_to_gamma(wall, shade));
            mesh.colored_vertex(v + down, ink(0x061620));
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 2, base + 3);
    }
    p.add(mesh);
    p.add(Shape::closed_line(top.to_vec(), (1.1, edge)));
    p.line(
        top[2..].iter().map(|v| *v + down).collect(),
        (1., edge.gamma_multiply(0.6)),
    );
    p.line_segment([top[5], top[6]], (1., ink(0xe1fff8).gamma_multiply(0.65)));
    for i in [2, 4, 5, 7] {
        p.line_segment([top[i], top[i] + down], (0.8, edge.gamma_multiply(0.58)));
    }
}

fn pins(p: &Painter, c: Pos2, side: f32) {
    for x_sign in [-1., 1.] {
        for i in 0..14 {
            let x = 9.5 + i as f32 * 6.;
            let a = c + vec2(x_sign * x, side * (96. - x) / 2.);
            let b = a + vec2(x_sign * 6., 3. * side);
            let bend = b + vec2(0., 5.);
            let foot = bend + vec2(x_sign * 5., 2.5 * side);
            let metal = if i % 5 == 1 {
                ink(0xf3b179)
            } else {
                ink(0x7cc9bd)
            };
            p.line(vec![a, b, bend, foot], (3.2, ink(0x061b24)));
            p.line_segment([b, bend], (2.4, metal.gamma_multiply(0.6)));
            p.line_segment([a, b], (2.2, metal));
            p.line_segment([bend, foot], (2.2, metal));
            p.line_segment([b, b + vec2(0., 1.)], (2., ink(0xfff5d6)));
        }
    }
}

pub fn draw(p: &Painter, rect: Rect, phase: Option<f32>) {
    let p = &p.with_clip_rect(rect);
    let c = rect.min + vec2(258., 83.);
    let mint = ink(0x62ffd0);
    glow(p, c, vec2(198., 110.), ink(0x16d994).gamma_multiply(0.26));
    traces(p, c, phase);
    glow(
        p,
        c + vec2(0., 19.),
        vec2(135., 70.),
        Color32::from_black_alpha(185),
    );
    let base = c + vec2(0., 3.);
    pins(p, base, -1.);
    plate(p, base, 97., 9., [0x285455, 0x133e43, 0x2d7872, 0x52ac98]);
    pins(p, base + vec2(0., 3.), 1.);
    plate(
        p,
        c - vec2(0., 4.),
        89.,
        6.,
        [0x164046, 0x10252e, 0x26cbac, 0x26bfa6],
    );
    let lid = c - vec2(0., 17.);
    plate(p, lid, 84., 12., [0x315964, 0x0e2a35, 0x37727a, 0x99f2d8]);
    p.add(Shape::closed_line(
        outline(lid, 76.).to_vec(),
        (1.5, ink(0x0a2932)),
    ));
    p.add(Shape::closed_line(
        outline(lid, 73.).to_vec(),
        (0.85, ink(0x468b84)),
    ));
    for sign in [-1., 1.] {
        for i in 0..4 {
            let x = 41. + i as f32 * 4.;
            let a = lid + sign * vec2(x, (63. - x) * 0.5);
            p.line_segment([a, a + sign * vec2(-4., -2.)], (1., ink(0x74b4a7)));
        }
    }
    // Inlaid double chevron. The bevels align with the edges of the lid.
    glow(p, lid, vec2(61., 33.), mint.gamma_multiply(0.25));
    for (y, color) in [(-15., 0xb2ffe5), (-2., 0x52fbc6)] {
        let apex = lid + vec2(0., y);
        let arrow = [apex + vec2(-24., 12.), apex, apex + vec2(24., 12.)];
        for (width, tint) in [(15., 0.09), (10., 0.16)] {
            p.line(arrow.to_vec(), (width, mint.gamma_multiply(tint)));
        }
        for sign in [-1., 1.] {
            let d = vec2(sign * 24., 12.);
            let h = vec2(0., 7.);
            p.add(Shape::convex_polygon(
                vec![apex, apex + d, apex + d + h, apex + h],
                ink(color).gamma_multiply(if sign < 0. { 1. } else { 0.92 }),
                (0.7, mint),
            ));
            p.line_segment([apex, apex + d], (1., ink(0xe2ffef)));
        }
    }
}
