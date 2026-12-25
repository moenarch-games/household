//! Generated meshes: boards, beams, bars and turned pieces, with textures at the same scale
//! everywhere.

use render_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use render_engine::mesh::MeshData;

/// A small repeatable random stream, for the looks alone.
#[derive(Clone, Copy, Debug)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995)
    }

    /// The next number in 0..1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
        x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
        #[allow(clippy::cast_precision_loss)]
        let unit = ((x ^ (x >> 15)) >> 8) as f32 / 16_777_216.0;
        unit
    }
}

/// Builds a mesh facet by facet.
pub struct Shaper {
    mesh: MeshData,
    /// Metres that one texture repeat covers.
    tile: f32,
    /// Where on the texture this mesh starts.
    offset: Vec2,
    color: Vec4,
}

impl Shaper {
    pub fn new(tile: f32) -> Self {
        Self {
            mesh: MeshData::default(),
            tile,
            offset: Vec2::ZERO,
            color: Vec4::ONE,
        }
    }

    pub fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    pub fn finish(mut self) -> MeshData {
        self.mesh
            .generate_tangents()
            .expect("facets have texture coordinates");
        self.mesh
    }

    fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        let index = u32::try_from(self.mesh.positions.len()).expect("a small mesh");
        self.mesh.positions.push(position);
        self.mesh.normals.push(normal);
        self.mesh.uvs.push(uv / self.tile + self.offset);
        self.mesh.colors.push(self.color);
        index
    }

    /// A flat convex polygon facing away from `inside`; `grain` maps a point onto the texture's
    /// plane (metres).
    fn facet(&mut self, corners: &[Vec3], inside: Vec3, grain: impl Fn(Vec3, Vec3) -> Vec2) {
        for i in 1..corners.len() - 1 {
            let (a, mut b, mut c) = (corners[0], corners[i], corners[i + 1]);
            let mut normal = (b - a).cross(c - a);
            if normal.length_squared() < 1e-12 {
                continue;
            }
            if normal.dot(a - inside) < 0.0 {
                (b, c) = (c, b);
                normal = -normal;
            }
            let normal = normal.normalize();
            let indices = [a, b, c].map(|p| self.vertex(p, normal, grain(p, normal)));
            self.mesh.indices.extend(indices);
        }
    }

    /// A box with chamfered edges in `place`, each corner pulled in by up to `rough` of its half
    /// extents. The texture's V runs along the box's longest side.
    pub fn block(&mut self, place: Mat4, half: Vec3, bevel: f32, rough: f32, seed: u32) {
        let mut dice = Dice::new(seed);
        let sign = |bit: usize, axis: usize| if bit >> axis & 1 == 1 { 1.0 } else { -1.0 };
        let mut faces = [[Vec3::ZERO; 3]; 8];
        for (corner, points) in faces.iter_mut().enumerate() {
            let signs = Vec3::new(sign(corner, 0), sign(corner, 1), sign(corner, 2));
            let pull = Vec3::new(dice.next(), dice.next(), dice.next()) * rough;
            let at = signs * half * (Vec3::ONE - pull);
            // The corner's point on each of its three faces.
            for (axis, point) in points.iter_mut().enumerate() {
                let mut inset = signs * bevel;
                inset[axis] = 0.0;
                *point = at - inset;
            }
        }
        let longest = (0..3)
            .max_by(|&a, &b| half[a].total_cmp(&half[b]))
            .unwrap_or(0);
        let start = Vec2::new(dice.next(), dice.next()) * self.tile;
        let grain = move |p: Vec3, normal: Vec3| {
            let n = normal.abs();
            let facing = if n.x >= n.y && n.x >= n.z {
                0
            } else if n.y >= n.z {
                1
            } else {
                2
            };
            let v = if facing == longest {
                (longest + 1) % 3
            } else {
                longest
            };
            let u = 3 - facing - v;
            Vec2::new(p[u], p[v]) + start
        };
        let mut local = Self::new(self.tile).offset(self.offset);
        local.color = self.color;
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [0, 1 << axis] {
                let ring = [0, 1 << b, 1 << b | 1 << c, 1 << c];
                local.facet(&ring.map(|r| faces[side | r][axis]), Vec3::ZERO, grain);
            }
            // The chamfers of the edges along `axis`.
            for r in [0, 1 << b, 1 << b | 1 << c, 1 << c] {
                let (from, to) = (faces[r], faces[r | 1 << axis]);
                local.facet(&[from[b], from[c], to[c], to[b]], Vec3::ZERO, grain);
            }
        }
        for points in &faces {
            local.facet(points, Vec3::ZERO, grain);
        }
        self.append(local.mesh, place);
    }

    /// A flat rectangle from `at` along `right` and `up`, facing `right` × `up`; its texture lies
    /// on it by the metre, or once over all of it.
    pub fn sheet(&mut self, at: Vec3, right: Vec3, up: Vec3, once: bool) {
        let normal = right.cross(up).normalize_or(Vec3::Y);
        let (wide, tall) = (right.length(), up.length());
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| {
            let uv = if once {
                Vec2::new(x, 1.0 - y) * self.tile
            } else {
                Vec2::new(x * wide, (1.0 - y) * tall)
            };
            self.vertex(at + right * x + up * y, normal, uv)
        });
        let [a, b, c, d] = corners;
        self.mesh.indices.extend([a, b, c, a, c, d]);
    }

    /// Adds `mesh` moved by `place` (a rotation and a translation).
    pub fn append(&mut self, mesh: MeshData, place: Mat4) {
        let start = u32::try_from(self.mesh.positions.len()).expect("a small mesh");
        let to = &mut self.mesh;
        to.positions
            .extend(mesh.positions.iter().map(|&p| place.transform_point3(p)));
        to.normals
            .extend(mesh.normals.iter().map(|&n| place.transform_vector3(n)));
        to.uvs.extend(mesh.uvs);
        to.colors.extend(mesh.colors);
        to.indices.extend(mesh.indices.iter().map(|i| start + i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_closed_and_keeps_to_its_size() {
        let half = Vec3::new(0.6, 0.3, 0.3);
        let mut shaper = Shaper::new(1.0);
        shaper.block(Mat4::IDENTITY, half, 0.03, 0.2, 7);
        let mesh = shaper.finish();
        assert!(mesh.positions.iter().all(|p| p.abs().cmple(half).all()));
        // The volume of a closed mesh seen from any point is the same.
        let volume = |from: Vec3| -> f32 {
            mesh.indices
                .chunks(3)
                .map(|t| {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize] - from);
                    a.dot(b.cross(c)) / 6.0
                })
                .sum()
        };
        let (here, there) = (volume(Vec3::ZERO), volume(Vec3::new(3.0, 5.0, -2.0)));
        assert!(here > 0.5 * 8.0 * half.element_product(), "{here}");
        assert!((here - there).abs() < 1e-3, "{here} {there}");
    }
}
