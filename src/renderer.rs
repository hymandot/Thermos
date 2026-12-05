use egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use egui::{Color32, Pos2, Rect, TextureFilter, TextureId, TexturesDelta};
use std::collections::HashMap;

#[derive(Default)]
pub struct Renderer {
    textures: HashMap<TextureId, Texture>,
}

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
    filter: TextureFilter,
}

impl Texture {
    fn sample(&self, uv: Pos2) -> [f32; 4] {
        let x = uv.x * self.size[0] as f32 - 0.5;
        let y = uv.y * self.size[1] as f32 - 0.5;
        let at = |x: isize, y: isize| {
            let x = x.clamp(0, self.size[0] as isize - 1) as usize;
            let y = y.clamp(0, self.size[1] as isize - 1) as usize;
            self.pixels[y * self.size[0] + x].to_array().map(f32::from)
        };
        if self.filter == TextureFilter::Nearest {
            return at(x.round() as isize, y.round() as isize);
        }
        let left = x.floor();
        let top = y.floor();
        let along_x = x - left;
        let along_y = y - top;
        let left = left as isize;
        let top = top as isize;
        let upper_left = at(left, top);
        let upper_right = at(left + 1, top);
        let lower_left = at(left, top + 1);
        let lower_right = at(left + 1, top + 1);
        std::array::from_fn(|channel| {
            let upper =
                upper_left[channel] + along_x * (upper_right[channel] - upper_left[channel]);
            let lower =
                lower_left[channel] + along_x * (lower_right[channel] - lower_left[channel]);
            upper + along_y * (lower - upper)
        })
    }
}

struct Target<'a> {
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    scale: f32,
}

struct Edge {
    x_step: f32,
    y_step: f32,
    inclusive: bool,
}

impl Edge {
    fn new(from: Pos2, to: Pos2) -> Self {
        let x = to.x - from.x;
        let y = to.y - from.y;
        Self {
            x_step: -y,
            y_step: x,
            inclusive: y < 0.0 || (y == 0.0 && x > 0.0),
        }
    }

    fn at(&self, origin: Pos2, point: Pos2) -> f32 {
        self.x_step * (point.x - origin.x) + self.y_step * (point.y - origin.y)
    }

    fn covers(&self, value: f32) -> bool {
        value > 0.0 || (self.inclusive && value == 0.0)
    }
}

fn pack(red: u32, green: u32, blue: u32) -> u32 {
    (red << 16) | (green << 8) | blue
}

fn blend(destination: u32, [red, green, blue, alpha]: [f32; 4]) -> u32 {
    let inverse_alpha = 1.0 - alpha / 255.0;
    let merge = |channel: f32, shift| {
        (channel + ((destination >> shift) & 255_u32) as f32 * inverse_alpha)
            .round()
            .min(255.0) as u32
    };
    pack(merge(red, 16), merge(green, 8), merge(blue, 0))
}

impl Target<'_> {
    fn triangle(&mut self, mut vertices: [Vertex; 3], clip: Rect, texture: &Texture) {
        for vertex in &mut vertices {
            vertex.pos.x *= self.scale;
            vertex.pos.y *= self.scale;
        }
        let [a, b, c] = vertices.map(|vertex| vertex.pos);
        let orientation = Edge::new(a, b).at(a, c);
        if orientation == 0.0 || !orientation.is_finite() {
            return;
        }
        if orientation < 0.0 {
            vertices.swap(1, 2);
        }
        let [a, b, c] = vertices.map(|vertex| vertex.pos);
        let x_start =
            a.x.min(b.x)
                .min(c.x)
                .max(clip.min.x * self.scale)
                .floor()
                .max(0.0) as usize;
        let x_end =
            a.x.max(b.x)
                .max(c.x)
                .min(clip.max.x * self.scale)
                .ceil()
                .min(self.width as f32) as usize;
        let y_start =
            a.y.min(b.y)
                .min(c.y)
                .max(clip.min.y * self.scale)
                .floor()
                .max(0.0) as usize;
        let y_end =
            a.y.max(b.y)
                .max(c.y)
                .min(clip.max.y * self.scale)
                .ceil()
                .min(self.height as f32) as usize;
        if x_start >= x_end || y_start >= y_end {
            return;
        }
        let edges = [Edge::new(b, c), Edge::new(c, a), Edge::new(a, b)];
        let colors = vertices.map(|vertex| vertex.color.to_array().map(f32::from));
        let white_texture = vertices
            .iter()
            .all(|vertex| vertex.uv == egui::epaint::WHITE_UV);
        let solid = colors[0] == colors[1] && colors[1] == colors[2];
        let opaque = white_texture && solid && colors[0][3] == 255.0;
        let solid_pixel = pack(
            colors[0][0] as u32,
            colors[0][1] as u32,
            colors[0][2] as u32,
        );
        let inverse_area = orientation.abs().recip();
        for y in y_start..y_end {
            let point = Pos2::new(x_start as f32 + 0.5, y as f32 + 0.5);
            let mut weights = [
                edges[0].at(b, point),
                edges[1].at(c, point),
                edges[2].at(a, point),
            ];
            for x in x_start..x_end {
                if edges[0].covers(weights[0])
                    && edges[1].covers(weights[1])
                    && edges[2].covers(weights[2])
                {
                    let destination = &mut self.pixels[y * self.width + x];
                    if opaque {
                        *destination = solid_pixel;
                    } else {
                        let [weight_a, weight_b, weight_c] =
                            weights.map(|weight| weight * inverse_area);
                        let interpolate =
                            |a: f32, b: f32, c: f32| a * weight_a + b * weight_b + c * weight_c;
                        let mut color = if solid {
                            colors[0]
                        } else {
                            std::array::from_fn(|index| {
                                interpolate(colors[0][index], colors[1][index], colors[2][index])
                            })
                        };
                        if !white_texture {
                            let [a, b, c] = vertices.map(|vertex| vertex.uv);
                            let texel = texture.sample(Pos2::new(
                                interpolate(a.x, b.x, c.x),
                                interpolate(a.y, b.y, c.y),
                            ));
                            for index in 0..4 {
                                color[index] *= texel[index] / 255.0;
                            }
                        }
                        *destination = blend(*destination, color);
                    }
                }
                for (weight, edge) in weights.iter_mut().zip(&edges) {
                    *weight += edge.x_step;
                }
            }
        }
    }
}

impl Renderer {
    pub fn render(
        &mut self,
        pixels: &mut [u32],
        size: [usize; 2],
        scale: f32,
        jobs: Vec<ClippedPrimitive>,
        delta: TexturesDelta,
    ) {
        for (id, update) in delta.set {
            let ImageData::Color(image) = update.image;
            if let Some([left, top]) = update.pos {
                if let Some(texture) = self.textures.get_mut(&id) {
                    for (row, pixels) in image.pixels.chunks_exact(image.size[0]).enumerate() {
                        let start = (top + row) * texture.size[0] + left;
                        texture.pixels[start..start + pixels.len()].copy_from_slice(pixels);
                    }
                    texture.filter = update.options.magnification;
                }
            } else {
                self.textures.insert(
                    id,
                    Texture {
                        size: image.size,
                        pixels: image.pixels.clone(),
                        filter: update.options.magnification,
                    },
                );
            }
        }
        pixels.fill(pack(15, 23, 31));
        let mut target = Target {
            pixels,
            width: size[0],
            height: size[1],
            scale,
        };
        for job in jobs {
            if let Primitive::Mesh(mesh) = job.primitive
                && let Some(texture) = self.textures.get(&mesh.texture_id)
            {
                for triangle in mesh.indices.chunks_exact(3) {
                    let vertices = [
                        mesh.vertices[triangle[0] as usize],
                        mesh.vertices[triangle[1] as usize],
                        mesh.vertices[triangle[2] as usize],
                    ];
                    target.triangle(vertices, job.clip_rect, texture);
                }
            }
        }
        for id in delta.free {
            self.textures.remove(&id);
        }
    }
}
