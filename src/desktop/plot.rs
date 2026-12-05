use super::style::{self, ACCENT, COOL, INPUT, LINE, MUTED, TEXT, WARM};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use thermos::engineering::{Analysis, Conditions, Layer, millimetres};
use thermos::materials::reference;
use thermos::reports::{display_number, interface_name};

pub fn layer_color(layer: &Layer, index: usize) -> Color32 {
    const CUSTOM: [[u8; 3]; 5] = [
        [225, 160, 102],
        [101, 194, 179],
        [143, 162, 222],
        [202, 139, 173],
        [176, 188, 124],
    ];
    let [red, green, blue] = reference(layer.reference_id.as_deref())
        .map_or(CUSTOM[index % CUSTOM.len()], |entry| entry.rgb);
    Color32::from_rgb(red, green, blue)
}

fn total_depth(analysis: &Analysis) -> f64 {
    analysis.depth_m.last().copied().unwrap_or(1.0)
}

pub fn cross_section(ui: &mut Ui, conditions: &Conditions, layers: &[Layer], analysis: &Analysis) {
    let (whole, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 88.0), Sense::hover());
    let painter = ui.painter_at(whole);
    let total = total_depth(analysis);
    let left = whole.left() + 1.0;
    let right = whole.right() - 1.0;
    let bar = Rect::from_min_max(
        pos2(left, whole.top() + 27.0),
        pos2(right, whole.top() + 66.0),
    );
    let x = |depth: f64| bar.left() + bar.width() * (depth / total) as f32;
    let font = FontId::proportional(12.0);
    for (x, alignment, side, temperature, color) in [
        (left, Align2::LEFT_TOP, "Indoors", conditions.indoor_c, WARM),
        (
            right,
            Align2::RIGHT_TOP,
            "Outdoors",
            conditions.outdoor_c,
            COOL,
        ),
    ] {
        painter.text(
            pos2(x, whole.top() + 2.0),
            alignment,
            format!("{side}  {} °C", display_number(temperature)),
            font.clone(),
            color,
        );
    }
    let mut hovered = None;
    for (index, layer) in layers.iter().enumerate() {
        let rectangle = Rect::from_min_max(
            pos2(x(analysis.depth_m[index]), bar.top()),
            pos2(x(analysis.depth_m[index + 1]), bar.bottom()),
        );
        let color = layer_color(layer, index);
        painter.rect_filled(rectangle, 0, color.gamma_multiply(0.66));
        painter.line_segment(
            [rectangle.left_top(), rectangle.left_bottom()],
            Stroke::new(1.0, INPUT),
        );
        if rectangle.width() > 33.0 {
            painter.text(
                rectangle.center(),
                Align2::CENTER_CENTER,
                format!("{}", index + 1),
                FontId::proportional(13.0),
                INPUT,
            );
        }
        if response
            .hover_pos()
            .is_some_and(|point| rectangle.contains(point))
        {
            hovered = Some(format!(
                "{} · {} mm · k {} W/(m·K)",
                layer.name,
                display_number(millimetres(layer.thickness_m)),
                display_number(layer.conductivity_w_mk)
            ));
        }
    }
    painter.rect_stroke(bar, 0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    painter.text(
        pos2(left, whole.bottom()),
        Align2::LEFT_BOTTOM,
        "0 mm",
        font.clone(),
        MUTED,
    );
    painter.text(
        pos2(right, whole.bottom()),
        Align2::RIGHT_BOTTOM,
        format!("{} mm", display_number(millimetres(total))),
        font,
        MUTED,
    );
    if let Some(tooltip) = hovered {
        response.on_hover_text(tooltip);
    }
}

pub fn profile(
    ui: &mut Ui,
    conditions: &Conditions,
    layers: &[Layer],
    analysis: &Analysis,
    height: f32,
) {
    let (whole, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(whole);
    let graph = Rect::from_min_max(whole.min + vec2(60.0, 13.0), whole.max - vec2(12.0, 27.0));
    let film_width = 17.0;
    let left = graph.left()
        + if conditions.inside_h_w_m2k.is_some() {
            film_width
        } else {
            0.0
        };
    let right = graph.right()
        - if conditions.outside_h_w_m2k.is_some() {
            film_width
        } else {
            0.0
        };
    let total = total_depth(analysis);
    let x = |depth: f64| left + (right - left) * (depth / total) as f32;
    let temp_low = conditions.indoor_c.min(conditions.outdoor_c);
    let temp_high = conditions.indoor_c.max(conditions.outdoor_c);
    let center = (temp_low + temp_high) / 2.0;
    let extent = ((temp_high - temp_low) * 1.12).max(0.1);
    let y = |temperature: f64| {
        graph.center().y - graph.height() * ((temperature - center) / extent) as f32
    };
    painter.rect_filled(graph, 4, INPUT);
    for (index, layer) in layers.iter().enumerate() {
        let start = x(analysis.depth_m[index]);
        let end = x(analysis.depth_m[index + 1]);
        let color = layer_color(layer, index);
        painter.rect_filled(
            Rect::from_min_max(pos2(start, graph.top()), pos2(end, graph.bottom())),
            0,
            color.linear_multiply(0.12),
        );
        painter.line_segment(
            [pos2(start, graph.top()), pos2(start, graph.bottom())],
            Stroke::new(1.0, LINE),
        );
    }
    let font = FontId::monospace(11.0);
    for tick in 0..=4 {
        let fraction = f64::from(tick) / 4.0;
        let temperature = center + extent * (0.5 - fraction);
        let at = y(temperature);
        painter.line_segment(
            [pos2(graph.left(), at), pos2(graph.right(), at)],
            Stroke::new(1.0, LINE),
        );
        painter.text(
            pos2(graph.left() - 6.0, at),
            Align2::RIGHT_CENTER,
            display_number(temperature),
            font.clone(),
            MUTED,
        );
    }
    let points: Vec<_> = analysis
        .depth_m
        .iter()
        .zip(&analysis.interface_c)
        .map(|(&depth, &temperature)| pos2(x(depth), y(temperature)))
        .collect();
    painter.add(Shape::line(points.clone(), Stroke::new(2.4, ACCENT)));
    if conditions.inside_h_w_m2k.is_some() {
        painter.line_segment(
            [pos2(graph.left(), y(conditions.indoor_c)), points[0]],
            Stroke::new(1.5, WARM),
        );
    }
    if conditions.outside_h_w_m2k.is_some() {
        painter.line_segment(
            [
                points[points.len() - 1],
                pos2(graph.right(), y(conditions.outdoor_c)),
            ],
            Stroke::new(1.5, COOL),
        );
    }
    painter.text(
        pos2(graph.left() + 6.0, whole.top()),
        Align2::LEFT_TOP,
        "°C",
        font.clone(),
        TEXT,
    );
    painter.text(
        pos2(left, graph.bottom() + 7.0),
        Align2::LEFT_TOP,
        "0",
        font.clone(),
        MUTED,
    );
    painter.text(
        pos2(right, graph.bottom() + 7.0),
        Align2::RIGHT_TOP,
        format!("{} mm", display_number(millimetres(total))),
        font,
        MUTED,
    );
    let mut nearest = None;
    if let Some(pointer) = response.hover_pos() {
        nearest = points
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.distance_sq(pointer).total_cmp(&b.distance_sq(pointer)))
            .filter(|(_, position)| position.distance(pointer) <= 16.0)
            .map(|(index, _)| index);
    }
    for (index, &point) in points.iter().enumerate() {
        if points.len() <= 20 || nearest == Some(index) {
            painter.circle_filled(
                point,
                if nearest == Some(index) { 5.0 } else { 3.2 },
                ACCENT,
            );
        }
    }
    if let Some(index) = nearest {
        response.on_hover_text(format!(
            "{} · {} °C at {} mm",
            interface_name(index, layers.len()),
            display_number(analysis.interface_c[index]),
            display_number(millimetres(analysis.depth_m[index]))
        ));
    }
}

pub fn sweep(ui: &mut Ui, extent_m: f64, samples: &[f64]) {
    let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
    let graph = Rect::from_min_max(whole.min + vec2(61.0, 12.0), whole.max - vec2(12.0, 29.0));
    let painter = ui.painter_at(whole);
    painter.rect_filled(graph, 4, INPUT);
    let max_value = samples.first().copied().unwrap_or(0.0).max(1e-12);
    let point = |index: usize, value: f64| -> Pos2 {
        pos2(
            graph.left() + graph.width() * index as f32 / (samples.len() - 1) as f32,
            graph.bottom() - graph.height() * (value / max_value) as f32,
        )
    };
    let font = FontId::monospace(11.0);
    for tick in 0..=4 {
        let value = max_value * f64::from(tick) / 4.0;
        let at = point(0, value).y;
        painter.line_segment(
            [pos2(graph.left(), at), pos2(graph.right(), at)],
            Stroke::new(1.0, LINE),
        );
        painter.text(
            pos2(graph.left() - 6.0, at),
            Align2::RIGHT_CENTER,
            display_number(value),
            font.clone(),
            MUTED,
        );
    }
    if samples.len() > 1 {
        painter.add(Shape::line(
            samples
                .iter()
                .enumerate()
                .map(|(index, &value)| point(index, value))
                .collect(),
            Stroke::new(2.4, ACCENT),
        ));
    }
    painter.text(
        pos2(graph.left() + 6.0, whole.top()),
        Align2::LEFT_TOP,
        "W",
        font.clone(),
        TEXT,
    );
    painter.text(
        pos2(graph.left(), graph.bottom() + 6.0),
        Align2::LEFT_TOP,
        "0",
        font.clone(),
        MUTED,
    );
    painter.text(
        pos2(graph.right(), graph.bottom() + 6.0),
        Align2::RIGHT_TOP,
        format!("{} mm", display_number(millimetres(extent_m))),
        font,
        MUTED,
    );
    style::muted(
        ui,
        "Added thickness on the horizontal axis; heat transfer magnitude on the vertical axis.",
    );
}
